//! Single-query KB search and `EXPLAIN` helpers.

use chrono::{DateTime, Utc};
use pgvector::Vector;
use sqlx::PgPool;
use uuid::Uuid;

use kb_core::{
    extractor::build_snippet,
    models::{
        CaptureSource, DEFAULT_KB_LIMIT, InboxState, KbError, KbRecordSummary, KbSearchQuery,
        KbSearchResult, KbSortDirection, KbSortField, KbTag, kb_record_uri,
    },
};

pub fn parse_tags_json(value: &serde_json::Value) -> Vec<KbTag> {
    serde_json::from_value::<Vec<KbTag>>(value.clone()).unwrap_or_default()
}

fn parse_offset_cursor(cursor: Option<&str>) -> Result<i64, KbError> {
    let Some(raw) = cursor.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(0);
    };
    raw.parse::<i64>()
        .ok()
        .filter(|v| *v >= 0)
        .ok_or_else(|| KbError::BadRequest("invalid pagination cursor".into()))
}

fn escape_ilike_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            c => out.push(c),
        }
    }
    out
}

#[derive(sqlx::FromRow)]
struct SearchRow {
    id: String,
    kb_database_id: Uuid,
    group_id: Option<String>,
    group_name: Option<String>,
    replicant_group_ids: Vec<String>,
    name: String,
    file_type: String,
    mime_type: Option<String>,
    uploaded: bool,
    content_location: Option<String>,
    inbox_state: String,
    capture_source: String,
    source_url: Option<String>,
    byte_size: i64,
    extracted_text: String,
    rank: f64,
    tags_json: serde_json::Value,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    total_count: i64,
}

fn map_search_rows(
    rows: Vec<SearchRow>,
    limit: i64,
    offset: i64,
) -> Result<KbSearchResult, KbError> {
    let total_count = rows.first().map_or(0, |r| r.total_count);
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let inbox_state = InboxState::parse(&row.inbox_state)?;
        let capture_source = CaptureSource::parse(&row.capture_source)?;
        let tags = parse_tags_json(&row.tags_json);
        let snippet = build_snippet(&row.extracted_text);
        let is_replicant = !row.replicant_group_ids.is_empty();
        let is_uploaded = row.uploaded && row.content_location.is_some();
        let content_location = is_uploaded.then_some(row.content_location).flatten();
        items.push(KbRecordSummary {
            uri: kb_record_uri(&row.id),
            id: row.id,
            kb_database_id: row.kb_database_id,
            group_id: row.group_id,
            group_name: row.group_name,
            replicant_group_ids: row.replicant_group_ids,
            is_replicant,
            name: row.name,
            file_type: row.file_type,
            mime_type: row.mime_type,
            uploaded: is_uploaded,
            content_location,
            inbox_state,
            capture_source,
            source_url: row.source_url,
            byte_size: row.byte_size,
            snippet,
            rank: row.rank,
            tags,
            created_at: row.created_at,
            updated_at: row.updated_at,
        });
    }

    let next_offset = offset + (items.len() as i64);
    let next_cursor =
        (next_offset < total_count && items.len() as i64 == limit).then(|| next_offset.to_string());

    Ok(KbSearchResult {
        items,
        total_count,
        next_cursor,
    })
}

/// Execute KB search in a single SQL query (zero N+1 tag/group/replicant fetches).
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for offline SQLx compatibility"
)]
pub async fn execute_single_search_query(
    pool: &PgPool,
    user_id: &str,
    query: &KbSearchQuery,
) -> Result<KbSearchResult, KbError> {
    let limit = query.limit.unwrap_or(DEFAULT_KB_LIMIT).clamp(1, 100);
    let offset = parse_offset_cursor(query.cursor.as_deref())?;
    let sort_field = query.sort.unwrap_or(KbSortField::Rank);
    let sort_dir = query.sort_direction.unwrap_or(KbSortDirection::Desc);
    let sort_key = match (sort_field, sort_dir) {
        (KbSortField::Rank, KbSortDirection::Asc) => "rank_asc",
        (KbSortField::Rank, KbSortDirection::Desc) => "rank_desc",
        (KbSortField::UpdatedAt, KbSortDirection::Asc) => "updated_asc",
        (KbSortField::UpdatedAt, KbSortDirection::Desc) => "updated_desc",
        (KbSortField::CreatedAt, KbSortDirection::Asc) => "created_asc",
        (KbSortField::CreatedAt, KbSortDirection::Desc) => "created_desc",
        (KbSortField::Name, KbSortDirection::Asc) => "name_asc",
        (KbSortField::Name, KbSortDirection::Desc) => "name_desc",
    };

    let inbox_state_str = query.inbox_state.map(|s| s.as_str().to_string());
    let file_types: Vec<String> = query
        .file_types
        .iter()
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let tag_names: Vec<String> = query
        .tag_names
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let tag_option_ids: Vec<String> = query.tag_option_ids.iter().map(Uuid::to_string).collect();

    let query_vec: Option<Vector> = query
        .query_embedding
        .as_ref()
        .map(|v| Vector::from(v.clone()));

    let q_text = query
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if let Some(search_text) = q_text {
        let escaped_like = format!("%{}%", escape_ilike_pattern(&search_text));
        if let Some(vec_ref) = query_vec {
            // Hybrid lexical + 1536-dim vector search in a single SQL query.
            let rows = sqlx::query_as::<_, SearchRow>(
                r#"
                WITH caller_sources AS (
                    SELECT $1::text AS source_id
                    UNION ALL
                    SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                    UNION ALL
                    SELECT cp.channel_id::text FROM comms_channel_participants cp
                    WHERE cp.user_id = $1 AND cp.left_at IS NULL
                ),
                ts_q AS (
                    SELECT (
                        websearch_to_tsquery('simple', $2) ||
                        websearch_to_tsquery('english', $2)
                    ) AS q
                ),
                readable_projects AS (
                    SELECT p.id FROM "Project" p
                    WHERE p."userId" = $1 AND p."deletedAt" IS NULL
                    UNION
                    SELECT ea.entity_id::text FROM entity_access ea
                    JOIN caller_sources cs ON cs.source_id = ea.source_id
                    WHERE ea.entity_type = 'project'
                ),
                readable_ids AS MATERIALIZED (
                    SELECT d.id FROM "Document" d
                    WHERE d.owner = $1 AND d."deletedAt" IS NULL
                    UNION
                    SELECT ea.entity_id::text FROM entity_access ea
                    JOIN caller_sources cs ON cs.source_id = ea.source_id
                    WHERE ea.entity_type = 'document'
                    UNION
                    SELECT d.id FROM "Document" d
                    JOIN readable_projects rp ON rp.id = d."projectId"
                    WHERE d."deletedAt" IS NULL
                    UNION
                    SELECT rg.record_id FROM kb_record_groups rg
                    JOIN readable_projects rp ON rp.id = rg.group_id
                    WHERE rg.is_primary = FALSE
                ),
                candidate_ids AS (
                    SELECT rm.document_id
                    FROM kb_record_meta rm
                    CROSS JOIN ts_q
                    WHERE rm.search_tsv @@ ts_q.q OR rm.title_snapshot ILIKE $13 ESCAPE '\'
                    UNION
                    (
                        -- The nearest of the records the caller can read and asked for: a
                        -- limit over everyone's would leave none of them once other people's
                        -- are nearer. OFFSET 0 measures distances only after the join and
                        -- keeps the approximate index, which ignores the join, out of it.
                        SELECT near.document_id
                        FROM (
                            SELECT rm2.document_id, rm2.embedding <=> $11::vector AS distance
                            FROM readable_ids r
                            JOIN kb_record_meta rm2 ON rm2.document_id = r.id
                            JOIN "Document" d2 ON d2.id = r.id AND d2."deletedAt" IS NULL
                            WHERE rm2.embedding IS NOT NULL
                              AND ($3::uuid IS NULL OR rm2.kb_database_id = $3)
                              AND ($5::text IS NULL OR rm2.inbox_state = $5)
                              AND (cardinality($6::text[]) = 0 OR lower(COALESCE(d2."fileType", '')) = ANY($6::text[]))
                              AND ($14::boolean IS NULL OR (rm2.source_object_id IS NOT NULL) = $14)
                              AND (
                                  $4::text IS NULL
                                  OR d2."projectId" = $4
                                  OR EXISTS (
                                      SELECT 1 FROM kb_record_groups rg
                                      WHERE rg.record_id = d2.id AND rg.group_id = $4
                                  )
                              )
                            OFFSET 0
                        ) near
                        WHERE 1.0 - near.distance >= 0.20
                        ORDER BY near.distance ASC
                        LIMIT 200
                    )
                ),
                scored AS (
                    SELECT
                        d.id AS id,
                        rm.kb_database_id AS kb_database_id,
                        CASE
                            WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                            WHEN p."userId" = $1 OR EXISTS (
                                SELECT 1 FROM entity_access ea
                                JOIN caller_sources cs ON cs.source_id = ea.source_id
                                WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                            ) THEN d."projectId"
                            ELSE NULL
                        END AS group_id,
                        CASE
                            WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                            WHEN p."userId" = $1 OR EXISTS (
                                SELECT 1 FROM entity_access ea
                                JOIN caller_sources cs ON cs.source_id = ea.source_id
                                WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                            ) THEN p.name
                            ELSE NULL
                        END AS group_name,
                        d.name AS name,
                        COALESCE(d."fileType", 'txt') AS file_type,
                        rm.mime_type AS mime_type,
                        d.uploaded AS uploaded,
                        rm.content_location AS content_location,
                        rm.inbox_state AS inbox_state,
                        rm.capture_source AS capture_source,
                        rm.source_url AS source_url,
                        rm.byte_size AS byte_size,
                        left(rm.extracted_text, 400) AS extracted_text,
                        (
                            CASE
                                WHEN rm.embedding IS NOT NULL THEN
                                    LEAST(1.0, ROUND(GREATEST(
                                        0.65 * LEAST(1.0, ts_rank_cd(rm.search_tsv, ts_q.q, 32)::float8 + CASE WHEN rm.title_snapshot ILIKE $13 ESCAPE '\' THEN 0.25 ELSE 0.0 END)
                                        + 0.35 * GREATEST(0.0, 1.0 - (rm.embedding <=> $11::vector)),
                                        0.85 * GREATEST(0.0, 1.0 - (rm.embedding <=> $11::vector))
                                    )::numeric, 4))::float8
                                ELSE
                                    LEAST(1.0, ROUND((
                                        LEAST(1.0, ts_rank_cd(rm.search_tsv, ts_q.q, 32)::float8 + CASE WHEN rm.title_snapshot ILIKE $13 ESCAPE '\' THEN 0.25 ELSE 0.0 END)
                                    )::numeric, 4))::float8
                            END
                        ) AS rank,
                        (d."createdAt" AT TIME ZONE 'UTC') AS created_at,
                        (d."updatedAt" AT TIME ZONE 'UTC') AS updated_at
                    FROM candidate_ids cid
                    JOIN kb_record_meta rm ON rm.document_id = cid.document_id
                    CROSS JOIN ts_q
                    JOIN "Document" d ON d.id = rm.document_id
                    LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
                    LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
                    WHERE d."deletedAt" IS NULL
                      AND (
                          d.owner = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'document'
                                AND ea.entity_id::text = d.id
                          )
                          OR (
                              d."projectId" IS NOT NULL
                              AND (
                                  (p.id IS NOT NULL AND p."userId" = $1)
                                  OR EXISTS (
                                      SELECT 1 FROM entity_access ea
                                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                                      WHERE ea.entity_type = 'project'
                                        AND ea.entity_id::text = d."projectId"
                                  )
                              )
                          )
                          OR EXISTS (
                              SELECT 1
                              FROM kb_record_groups rg
                              LEFT JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                              WHERE rg.record_id = d.id
                                AND rg.is_primary = FALSE
                                AND (
                                    (rp.id IS NOT NULL AND rp."userId" = $1)
                                    OR EXISTS (
                                        SELECT 1 FROM entity_access ea
                                        JOIN caller_sources cs ON cs.source_id = ea.source_id
                                        WHERE ea.entity_type = 'project'
                                          AND ea.entity_id::text = rg.group_id
                                    )
                                )
                          )
                      )
                      AND ($3::uuid IS NULL OR rm.kb_database_id = $3)
                      AND (
                          $4::text IS NULL
                          OR d."projectId" = $4
                          OR EXISTS (
                              SELECT 1 FROM kb_record_groups rg
                              WHERE rg.record_id = d.id AND rg.group_id = $4
                          )
                      )
                      AND ($5::text IS NULL OR rm.inbox_state = $5)
                      AND (cardinality($6::text[]) = 0 OR lower(COALESCE(d."fileType", '')) = ANY($6::text[]))
                      AND ($14::boolean IS NULL OR (rm.source_object_id IS NOT NULL) = $14)
                      AND (
                          (cardinality($7::text[]) = 0 AND cardinality($8::text[]) = 0)
                          OR EXISTS (
                              SELECT 1
                              FROM entity_properties ep
                              CROSS JOIN LATERAL jsonb_array_elements_text(
                                  CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                              ) AS opt_id(val)
                              JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                              JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                              WHERE ep.entity_id = d.id
                                AND ep.entity_type = 'DOCUMENT'::property_entity_type
                                AND (
                                    (pd.team_id IS NULL AND pd.user_id = $1)
                                    OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                                )
                                AND (
                                    (cardinality($7::text[]) > 0 AND lower(po.string_value) = ANY($7::text[]))
                                    OR (cardinality($8::text[]) > 0 AND po.id::text = ANY($8::text[]))
                                )
                          )
                      )
                ),
                paged AS (
                    SELECT s.*, COUNT(*) OVER() AS total_count
                    FROM scored s
                    ORDER BY
                        CASE WHEN $12 = 'rank_desc' THEN s.rank END DESC,
                        CASE WHEN $12 = 'rank_asc' THEN s.rank END ASC,
                        CASE WHEN $12 = 'updated_desc' THEN s.updated_at END DESC,
                        CASE WHEN $12 = 'updated_asc' THEN s.updated_at END ASC,
                        CASE WHEN $12 = 'created_desc' THEN s.created_at END DESC,
                        CASE WHEN $12 = 'created_asc' THEN s.created_at END ASC,
                        CASE WHEN $12 = 'name_asc' THEN lower(s.name) END ASC,
                        CASE WHEN $12 = 'name_desc' THEN lower(s.name) END DESC,
                        s.updated_at DESC,
                        s.id DESC
                    LIMIT $9 OFFSET $10
                )
                SELECT
                    s.id,
                    s.kb_database_id,
                    s.group_id,
                    s.group_name,
                    COALESCE((
                        SELECT ARRAY_AGG(rg.group_id ORDER BY rg.created_at ASC, rg.group_id ASC)
                        FROM kb_record_groups rg
                        JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                        WHERE rg.record_id = s.id
                          AND rg.is_primary = FALSE
                          AND (
                              rp."userId" = $1
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project'
                                    AND ea.entity_id::text = rg.group_id
                              )
                          )
                    ), ARRAY[]::text[]) AS replicant_group_ids,
                    s.name,
                    s.file_type,
                    s.mime_type,
                    s.uploaded,
                    s.content_location,
                    s.inbox_state,
                    s.capture_source,
                    s.source_url,
                    s.byte_size,
                    s.extracted_text,
                    s.rank,
                    COALESCE((
                        SELECT jsonb_agg(
                            jsonb_build_object(
                                'optionId', po.id,
                                'name', po.string_value,
                                'color', po.color
                            )
                            ORDER BY po.string_value
                        )
                        FROM entity_properties ep
                        CROSS JOIN LATERAL jsonb_array_elements_text(
                            CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                        ) AS opt_id(val)
                        JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                        JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                        WHERE ep.entity_id = s.id
                          AND ep.entity_type = 'DOCUMENT'::property_entity_type
                          AND (
                              (pd.team_id IS NULL AND pd.user_id = $1)
                              OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                          )
                    ), '[]'::jsonb) AS tags_json,
                    s.created_at,
                    s.updated_at,
                    s.total_count
                FROM paged s
                "#,
            )
            .bind(user_id)
            .bind(&search_text)
            .bind(query.database_id)
            .bind(query.group_id.as_deref())
            .bind(inbox_state_str.as_deref())
            .bind(&file_types)
            .bind(&tag_names)
            .bind(&tag_option_ids)
            .bind(limit)
            .bind(offset)
            .bind(vec_ref)
            .bind(sort_key)
            .bind(&escaped_like)
            .bind(query.quotes)
            .fetch_all(pool)
            .await
            .map_err(anyhow::Error::from)?;

            map_search_rows(rows, limit, offset)
        } else {
            // Fast GIN/trigram lexical search path when no query embedding is supplied.
            let rows = sqlx::query_as::<_, SearchRow>(
                r#"
                WITH caller_sources AS (
                    SELECT $1::text AS source_id
                    UNION ALL
                    SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                    UNION ALL
                    SELECT cp.channel_id::text FROM comms_channel_participants cp
                    WHERE cp.user_id = $1 AND cp.left_at IS NULL
                ),
                ts_q AS (
                    SELECT (
                        websearch_to_tsquery('simple', $2) ||
                        websearch_to_tsquery('english', $2)
                    ) AS q
                ),
                scored AS (
                    SELECT
                        d.id AS id,
                        rm.kb_database_id AS kb_database_id,
                        CASE
                            WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                            WHEN p."userId" = $1 OR EXISTS (
                                SELECT 1 FROM entity_access ea
                                JOIN caller_sources cs ON cs.source_id = ea.source_id
                                WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                            ) THEN d."projectId"
                            ELSE NULL
                        END AS group_id,
                        CASE
                            WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                            WHEN p."userId" = $1 OR EXISTS (
                                SELECT 1 FROM entity_access ea
                                JOIN caller_sources cs ON cs.source_id = ea.source_id
                                WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                            ) THEN p.name
                            ELSE NULL
                        END AS group_name,
                        d.name AS name,
                        COALESCE(d."fileType", 'txt') AS file_type,
                        rm.mime_type AS mime_type,
                        d.uploaded AS uploaded,
                        rm.content_location AS content_location,
                        rm.inbox_state AS inbox_state,
                        rm.capture_source AS capture_source,
                        rm.source_url AS source_url,
                        rm.byte_size AS byte_size,
                        left(rm.extracted_text, 400) AS extracted_text,
                        LEAST(1.0, ROUND((
                            LEAST(1.0, ts_rank_cd(rm.search_tsv, ts_q.q, 32)::float8 + CASE WHEN rm.title_snapshot ILIKE $12 ESCAPE '\' THEN 0.25 ELSE 0.0 END)
                        )::numeric, 4))::float8 AS rank,
                        (d."createdAt" AT TIME ZONE 'UTC') AS created_at,
                        (d."updatedAt" AT TIME ZONE 'UTC') AS updated_at
                    FROM kb_record_meta rm
                    CROSS JOIN ts_q
                    JOIN "Document" d ON d.id = rm.document_id
                    LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
                    LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
                    WHERE d."deletedAt" IS NULL
                      AND (rm.search_tsv @@ ts_q.q OR rm.title_snapshot ILIKE $12 ESCAPE '\')
                      AND (
                          d.owner = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'document'
                                AND ea.entity_id::text = d.id
                          )
                          OR (
                              d."projectId" IS NOT NULL
                              AND (
                                  (p.id IS NOT NULL AND p."userId" = $1)
                                  OR EXISTS (
                                      SELECT 1 FROM entity_access ea
                                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                                      WHERE ea.entity_type = 'project'
                                        AND ea.entity_id::text = d."projectId"
                                  )
                              )
                          )
                          OR EXISTS (
                              SELECT 1
                              FROM kb_record_groups rg
                              LEFT JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                              WHERE rg.record_id = d.id
                                AND rg.is_primary = FALSE
                                AND (
                                    (rp.id IS NOT NULL AND rp."userId" = $1)
                                    OR EXISTS (
                                        SELECT 1 FROM entity_access ea
                                        JOIN caller_sources cs ON cs.source_id = ea.source_id
                                        WHERE ea.entity_type = 'project'
                                          AND ea.entity_id::text = rg.group_id
                                    )
                                )
                          )
                      )
                      AND ($3::uuid IS NULL OR rm.kb_database_id = $3)
                      AND (
                          $4::text IS NULL
                          OR d."projectId" = $4
                          OR EXISTS (
                              SELECT 1 FROM kb_record_groups rg
                              WHERE rg.record_id = d.id AND rg.group_id = $4
                          )
                      )
                      AND ($5::text IS NULL OR rm.inbox_state = $5)
                      AND (cardinality($6::text[]) = 0 OR lower(COALESCE(d."fileType", '')) = ANY($6::text[]))
                      AND ($13::boolean IS NULL OR (rm.source_object_id IS NOT NULL) = $13)
                      AND (
                          (cardinality($7::text[]) = 0 AND cardinality($8::text[]) = 0)
                          OR EXISTS (
                              SELECT 1
                              FROM entity_properties ep
                              CROSS JOIN LATERAL jsonb_array_elements_text(
                                  CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                              ) AS opt_id(val)
                              JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                              JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                              WHERE ep.entity_id = d.id
                                AND ep.entity_type = 'DOCUMENT'::property_entity_type
                                AND (
                                    (pd.team_id IS NULL AND pd.user_id = $1)
                                    OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                                )
                                AND (
                                    (cardinality($7::text[]) > 0 AND lower(po.string_value) = ANY($7::text[]))
                                    OR (cardinality($8::text[]) > 0 AND po.id::text = ANY($8::text[]))
                                )
                          )
                      )
                ),
                paged AS (
                    SELECT s.*, COUNT(*) OVER() AS total_count
                    FROM scored s
                    ORDER BY
                        CASE WHEN $11 = 'rank_desc' THEN s.rank END DESC,
                        CASE WHEN $11 = 'rank_asc' THEN s.rank END ASC,
                        CASE WHEN $11 = 'updated_desc' THEN s.updated_at END DESC,
                        CASE WHEN $11 = 'updated_asc' THEN s.updated_at END ASC,
                        CASE WHEN $11 = 'created_desc' THEN s.created_at END DESC,
                        CASE WHEN $11 = 'created_asc' THEN s.created_at END ASC,
                        CASE WHEN $11 = 'name_asc' THEN lower(s.name) END ASC,
                        CASE WHEN $11 = 'name_desc' THEN lower(s.name) END DESC,
                        s.updated_at DESC,
                        s.id DESC
                    LIMIT $9 OFFSET $10
                )
                SELECT
                    s.id,
                    s.kb_database_id,
                    s.group_id,
                    s.group_name,
                    COALESCE((
                        SELECT ARRAY_AGG(rg.group_id ORDER BY rg.created_at ASC, rg.group_id ASC)
                        FROM kb_record_groups rg
                        JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                        WHERE rg.record_id = s.id
                          AND rg.is_primary = FALSE
                          AND (
                              rp."userId" = $1
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project'
                                    AND ea.entity_id::text = rg.group_id
                              )
                          )
                    ), ARRAY[]::text[]) AS replicant_group_ids,
                    s.name,
                    s.file_type,
                    s.mime_type,
                    s.uploaded,
                    s.content_location,
                    s.inbox_state,
                    s.capture_source,
                    s.source_url,
                    s.byte_size,
                    s.extracted_text,
                    s.rank,
                    COALESCE((
                        SELECT jsonb_agg(
                            jsonb_build_object(
                                'optionId', po.id,
                                'name', po.string_value,
                                'color', po.color
                            )
                            ORDER BY po.string_value
                        )
                        FROM entity_properties ep
                        CROSS JOIN LATERAL jsonb_array_elements_text(
                            CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                        ) AS opt_id(val)
                        JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                        JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                        WHERE ep.entity_id = s.id
                          AND ep.entity_type = 'DOCUMENT'::property_entity_type
                          AND (
                              (pd.team_id IS NULL AND pd.user_id = $1)
                              OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                          )
                    ), '[]'::jsonb) AS tags_json,
                    s.created_at,
                    s.updated_at,
                    s.total_count
                FROM paged s
                "#,
            )
            .bind(user_id)
            .bind(&search_text)
            .bind(query.database_id)
            .bind(query.group_id.as_deref())
            .bind(inbox_state_str.as_deref())
            .bind(&file_types)
            .bind(&tag_names)
            .bind(&tag_option_ids)
            .bind(limit)
            .bind(offset)
            .bind(sort_key)
            .bind(&escaped_like)
            .bind(query.quotes)
            .fetch_all(pool)
            .await
            .map_err(anyhow::Error::from)?;

            map_search_rows(rows, limit, offset)
        }
    } else if sort_field == KbSortField::Rank
        && sort_dir == KbSortDirection::Desc
        && let Some(vec_ref) = query_vec
    {
        // Dedicated HNSW-ordered vector-only search path without CASE sorting (#24).
        let rows = sqlx::query_as::<_, SearchRow>(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            ),
            filtered_ids AS (
                SELECT d.id
                FROM kb_record_meta rm
                JOIN "Document" d ON d.id = rm.document_id
                LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
                WHERE d."deletedAt" IS NULL
                  AND rm.embedding IS NOT NULL
                  AND (
                      d.owner = $1
                      OR EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'document'
                            AND ea.entity_id::text = d.id
                      )
                      OR (
                          d."projectId" IS NOT NULL
                          AND (
                              (p.id IS NOT NULL AND p."userId" = $1)
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project'
                                    AND ea.entity_id::text = d."projectId"
                              )
                          )
                      )
                      OR EXISTS (
                          SELECT 1
                          FROM kb_record_groups rg
                          LEFT JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                          WHERE rg.record_id = d.id
                            AND rg.is_primary = FALSE
                            AND (
                                (rp.id IS NOT NULL AND rp."userId" = $1)
                                OR EXISTS (
                                    SELECT 1 FROM entity_access ea
                                    JOIN caller_sources cs ON cs.source_id = ea.source_id
                                    WHERE ea.entity_type = 'project'
                                      AND ea.entity_id::text = rg.group_id
                                )
                            )
                      )
                  )
                  AND ($2::uuid IS NULL OR rm.kb_database_id = $2)
                  AND (
                      $3::text IS NULL
                      OR d."projectId" = $3
                      OR EXISTS (
                          SELECT 1 FROM kb_record_groups rg
                          WHERE rg.record_id = d.id AND rg.group_id = $3
                      )
                  )
                  AND ($4::text IS NULL OR rm.inbox_state = $4)
                  AND (cardinality($5::text[]) = 0 OR lower(COALESCE(d."fileType", '')) = ANY($5::text[]))
                  AND ($11::boolean IS NULL OR (rm.source_object_id IS NOT NULL) = $11)
                  AND (
                      (cardinality($6::text[]) = 0 AND cardinality($7::text[]) = 0)
                      OR EXISTS (
                          SELECT 1
                          FROM entity_properties ep
                          CROSS JOIN LATERAL jsonb_array_elements_text(
                              CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                          ) AS opt_id(val)
                          JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                          JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                          WHERE ep.entity_id = d.id
                            AND ep.entity_type = 'DOCUMENT'::property_entity_type
                            AND (
                                (pd.team_id IS NULL AND pd.user_id = $1)
                                OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                            )
                            AND (
                                (cardinality($6::text[]) > 0 AND lower(po.string_value) = ANY($6::text[]))
                                OR (cardinality($7::text[]) > 0 AND po.id::text = ANY($7::text[]))
                            )
                      )
                  )
            ),
            top_vec AS (
                SELECT
                    d.id AS id,
                    rm.kb_database_id AS kb_database_id,
                    CASE
                        WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                        WHEN p."userId" = $1 OR EXISTS (
                            SELECT 1 FROM entity_access ea
                            JOIN caller_sources cs ON cs.source_id = ea.source_id
                            WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                        ) THEN d."projectId"
                        ELSE NULL
                    END AS group_id,
                    CASE
                        WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                        WHEN p."userId" = $1 OR EXISTS (
                            SELECT 1 FROM entity_access ea
                            JOIN caller_sources cs ON cs.source_id = ea.source_id
                            WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                        ) THEN p.name
                        ELSE NULL
                    END AS group_name,
                    d.name AS name,
                    COALESCE(d."fileType", 'txt') AS file_type,
                    rm.mime_type AS mime_type,
                    d.uploaded AS uploaded,
                    rm.content_location AS content_location,
                    rm.inbox_state AS inbox_state,
                    rm.capture_source AS capture_source,
                    rm.source_url AS source_url,
                    rm.byte_size AS byte_size,
                    left(rm.extracted_text, 400) AS extracted_text,
                    GREATEST(0.0, ROUND((1.0 - (rm.embedding <=> $10::vector))::numeric, 4))::float8 AS rank,
                    (rm.embedding <=> $10::vector) AS vec_dist,
                    (d."createdAt" AT TIME ZONE 'UTC') AS created_at,
                    (d."updatedAt" AT TIME ZONE 'UTC') AS updated_at
                FROM kb_record_meta rm
                JOIN filtered_ids f ON f.id = rm.document_id
                JOIN "Document" d ON d.id = rm.document_id
                LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
                LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
                WHERE rm.embedding IS NOT NULL
                ORDER BY rm.embedding <=> $10::vector ASC, d.id DESC
                LIMIT $8 OFFSET $9
            )
            SELECT
                s.id,
                s.kb_database_id,
                s.group_id,
                s.group_name,
                COALESCE((
                    SELECT ARRAY_AGG(rg.group_id ORDER BY rg.created_at ASC, rg.group_id ASC)
                    FROM kb_record_groups rg
                    JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                    WHERE rg.record_id = s.id
                      AND rg.is_primary = FALSE
                      AND (
                          rp."userId" = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = rg.group_id
                          )
                      )
                ), ARRAY[]::text[]) AS replicant_group_ids,
                s.name,
                s.file_type,
                s.mime_type,
                s.uploaded,
                s.content_location,
                s.inbox_state,
                s.capture_source,
                s.source_url,
                s.byte_size,
                s.extracted_text,
                s.rank,
                COALESCE((
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'optionId', po.id,
                            'name', po.string_value,
                            'color', po.color
                        )
                        ORDER BY po.string_value
                    )
                    FROM entity_properties ep
                    CROSS JOIN LATERAL jsonb_array_elements_text(
                        CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                    ) AS opt_id(val)
                    JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                    JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                    WHERE ep.entity_id = s.id
                      AND ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND (
                          (pd.team_id IS NULL AND pd.user_id = $1)
                          OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                      )
                ), '[]'::jsonb) AS tags_json,
                s.created_at,
                s.updated_at,
                (SELECT COUNT(*) FROM filtered_ids) AS total_count
            FROM top_vec s
            ORDER BY s.vec_dist ASC, s.id DESC
            "#,
        )
        .bind(user_id)
        .bind(query.database_id)
        .bind(query.group_id.as_deref())
        .bind(inbox_state_str.as_deref())
        .bind(&file_types)
        .bind(&tag_names)
        .bind(&tag_option_ids)
        .bind(limit)
        .bind(offset)
        .bind(vec_ref)
        .bind(query.quotes)
        .fetch_all(pool)
        .await
        .map_err(anyhow::Error::from)?;

        map_search_rows(rows, limit, offset)
    } else {
        let rows = sqlx::query_as::<_, SearchRow>(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            ),
            filtered AS (
                SELECT
                    d.id AS id,
                    rm.kb_database_id AS kb_database_id,
                    CASE
                        WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                        WHEN p."userId" = $1 OR EXISTS (
                            SELECT 1 FROM entity_access ea
                            JOIN caller_sources cs ON cs.source_id = ea.source_id
                            WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                        ) THEN d."projectId"
                        ELSE NULL
                    END AS group_id,
                    CASE
                        WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                        WHEN p."userId" = $1 OR EXISTS (
                            SELECT 1 FROM entity_access ea
                            JOIN caller_sources cs ON cs.source_id = ea.source_id
                            WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
                        ) THEN p.name
                        ELSE NULL
                    END AS group_name,
                    d.name AS name,
                    COALESCE(d."fileType", 'txt') AS file_type,
                    rm.mime_type AS mime_type,
                    d.uploaded AS uploaded,
                    rm.content_location AS content_location,
                    rm.inbox_state AS inbox_state,
                    rm.capture_source AS capture_source,
                    rm.source_url AS source_url,
                    rm.byte_size AS byte_size,
                    left(rm.extracted_text, 400) AS extracted_text,
                    (
                        CASE
                            WHEN $10::vector IS NOT NULL AND rm.embedding IS NOT NULL THEN
                                GREATEST(0.0, ROUND((1.0 - (rm.embedding <=> $10::vector))::numeric, 4))::float8
                            WHEN $11 = 'rank_desc' OR $11 = 'rank_asc' THEN
                                ROUND((1.0 / (1.0 + GREATEST(0.0, EXTRACT(EPOCH FROM (NOW() - rm.updated_at)) / 86400.0) / 30.0))::numeric, 4)::float8
                            ELSE 1.0::float8
                        END
                    ) AS rank,
                    (d."createdAt" AT TIME ZONE 'UTC') AS created_at,
                    (d."updatedAt" AT TIME ZONE 'UTC') AS updated_at
                FROM kb_record_meta rm
                JOIN "Document" d ON d.id = rm.document_id
                LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
                LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
                WHERE d."deletedAt" IS NULL
                  AND (
                      d.owner = $1
                      OR EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'document'
                            AND ea.entity_id::text = d.id
                      )
                      OR (
                          d."projectId" IS NOT NULL
                          AND (
                              (p.id IS NOT NULL AND p."userId" = $1)
                              OR EXISTS (
                                  SELECT 1 FROM entity_access ea
                                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                                  WHERE ea.entity_type = 'project'
                                    AND ea.entity_id::text = d."projectId"
                              )
                          )
                      )
                      OR EXISTS (
                          SELECT 1
                          FROM kb_record_groups rg
                          LEFT JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                          WHERE rg.record_id = d.id
                            AND rg.is_primary = FALSE
                            AND (
                                (rp.id IS NOT NULL AND rp."userId" = $1)
                                OR EXISTS (
                                    SELECT 1 FROM entity_access ea
                                    JOIN caller_sources cs ON cs.source_id = ea.source_id
                                    WHERE ea.entity_type = 'project'
                                      AND ea.entity_id::text = rg.group_id
                                )
                            )
                      )
                  )
                  AND ($2::uuid IS NULL OR rm.kb_database_id = $2)
                  AND (
                      $3::text IS NULL
                      OR d."projectId" = $3
                      OR EXISTS (
                          SELECT 1 FROM kb_record_groups rg
                          WHERE rg.record_id = d.id AND rg.group_id = $3
                      )
                  )
                  AND ($4::text IS NULL OR rm.inbox_state = $4)
                  AND (cardinality($5::text[]) = 0 OR lower(COALESCE(d."fileType", '')) = ANY($5::text[]))
                  AND ($12::boolean IS NULL OR (rm.source_object_id IS NOT NULL) = $12)
                  AND (
                      (cardinality($6::text[]) = 0 AND cardinality($7::text[]) = 0)
                      OR EXISTS (
                          SELECT 1
                          FROM entity_properties ep
                          CROSS JOIN LATERAL jsonb_array_elements_text(
                              CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                          ) AS opt_id(val)
                          JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                          JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                          WHERE ep.entity_id = d.id
                            AND ep.entity_type = 'DOCUMENT'::property_entity_type
                            AND (
                                (pd.team_id IS NULL AND pd.user_id = $1)
                                OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                            )
                            AND (
                                (cardinality($6::text[]) > 0 AND lower(po.string_value) = ANY($6::text[]))
                                OR (cardinality($7::text[]) > 0 AND po.id::text = ANY($7::text[]))
                            )
                      )
                  )
            ),
            paged AS (
                SELECT s.*, COUNT(*) OVER() AS total_count
                FROM filtered s
                ORDER BY
                    CASE WHEN $11 = 'rank_desc' THEN s.rank END DESC,
                    CASE WHEN $11 = 'rank_asc' THEN s.rank END ASC,
                    CASE WHEN $11 = 'updated_desc' THEN s.updated_at END DESC,
                    CASE WHEN $11 = 'updated_asc' THEN s.updated_at END ASC,
                    CASE WHEN $11 = 'created_desc' THEN s.created_at END DESC,
                    CASE WHEN $11 = 'created_asc' THEN s.created_at END ASC,
                    CASE WHEN $11 = 'name_asc' THEN lower(s.name) END ASC,
                    CASE WHEN $11 = 'name_desc' THEN lower(s.name) END DESC,
                    s.updated_at DESC,
                    s.id DESC
                LIMIT $8 OFFSET $9
            )
            SELECT
                s.id,
                s.kb_database_id,
                s.group_id,
                s.group_name,
                COALESCE((
                    SELECT ARRAY_AGG(rg.group_id ORDER BY rg.created_at ASC, rg.group_id ASC)
                    FROM kb_record_groups rg
                    JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                    WHERE rg.record_id = s.id
                      AND rg.is_primary = FALSE
                      AND (
                          rp."userId" = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project'
                                AND ea.entity_id::text = rg.group_id
                          )
                      )
                ), ARRAY[]::text[]) AS replicant_group_ids,
                s.name,
                s.file_type,
                s.mime_type,
                s.uploaded,
                s.content_location,
                s.inbox_state,
                s.capture_source,
                s.source_url,
                s.byte_size,
                s.extracted_text,
                s.rank,
                COALESCE((
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'optionId', po.id,
                            'name', po.string_value,
                            'color', po.color
                        )
                        ORDER BY po.string_value
                    )
                    FROM entity_properties ep
                    CROSS JOIN LATERAL jsonb_array_elements_text(
                        CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
                    ) AS opt_id(val)
                    JOIN property_definitions pd ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
                    JOIN property_options po ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
                    WHERE ep.entity_id = s.id
                      AND ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND (
                          (pd.team_id IS NULL AND pd.user_id = $1)
                          OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                      )
                ), '[]'::jsonb) AS tags_json,
                s.created_at,
                s.updated_at,
                s.total_count
            FROM paged s
            "#,
        )
        .bind(user_id)
        .bind(query.database_id)
        .bind(query.group_id.as_deref())
        .bind(inbox_state_str.as_deref())
        .bind(&file_types)
        .bind(&tag_names)
        .bind(&tag_option_ids)
        .bind(limit)
        .bind(offset)
        .bind(query_vec)
        .bind(sort_key)
        .bind(query.quotes)
        .fetch_all(pool)
        .await
        .map_err(anyhow::Error::from)?;

        map_search_rows(rows, limit, offset)
    }
}

/// Run `EXPLAIN (ANALYZE, BUFFERS, FORMAT TEXT)` for the production FTS + ACL KB search query shape.
#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for offline SQLx compatibility"
)]
pub(crate) async fn explain_search_query(
    pool: &PgPool,
    user_id: &str,
    search_text: &str,
) -> Result<Vec<String>, KbError> {
    let escaped = format!("%{}%", escape_ilike_pattern(search_text));
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        EXPLAIN (ANALYZE, BUFFERS, FORMAT TEXT)
        WITH caller_sources AS (
            SELECT $1::text AS source_id
            UNION ALL
            SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
            UNION ALL
            SELECT cp.channel_id::text FROM comms_channel_participants cp
            WHERE cp.user_id = $1 AND cp.left_at IS NULL
        ),
        ts_q AS (
            SELECT (
                websearch_to_tsquery('simple', $2) ||
                websearch_to_tsquery('english', $2)
            ) AS q
        )
        SELECT d.id
        FROM kb_record_meta rm
        CROSS JOIN ts_q
        JOIN "Document" d ON d.id = rm.document_id
        LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
        WHERE d."deletedAt" IS NULL
          AND (rm.search_tsv @@ ts_q.q OR rm.title_snapshot ILIKE $3 ESCAPE '\')
          AND (
              d.owner = $1
              OR EXISTS (
                  SELECT 1 FROM entity_access ea
                  JOIN caller_sources cs ON cs.source_id = ea.source_id
                  WHERE ea.entity_type = 'document'
                    AND ea.entity_id::text = d.id
              )
              OR (
                  d."projectId" IS NOT NULL
                  AND (
                      (p.id IS NOT NULL AND p."userId" = $1)
                      OR EXISTS (
                          SELECT 1 FROM entity_access ea
                          JOIN caller_sources cs ON cs.source_id = ea.source_id
                          WHERE ea.entity_type = 'project'
                            AND ea.entity_id::text = d."projectId"
                      )
                  )
              )
          )
        ORDER BY d."updatedAt" DESC, d.id DESC
        LIMIT 25
        "#,
    )
    .bind(user_id)
    .bind(search_text)
    .bind(escaped)
    .fetch_all(pool)
    .await
    .map_err(anyhow::Error::from)?;

    Ok(rows.into_iter().map(|r| r.0).collect())
}
