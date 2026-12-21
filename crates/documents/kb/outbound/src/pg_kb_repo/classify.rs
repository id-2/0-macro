//! PostgreSQL data loader for DEVONthink-style KB Classify auto-filing recommendations.

use pgvector::Vector;
use uuid::Uuid;

use super::PgKbRepo;
use super::search::parse_tags_json;
use kb_core::{
    classify::{ClassifyCandidateGroup, ClassifyInput, ClassifyPeerRecord},
    models::{KbError, KbTag},
};

#[derive(sqlx::FromRow)]
struct TargetClassifyRow {
    id: String,
    kb_database_id: Uuid,
    name: String,
    extracted_text: String,
    primary_group_id: Option<String>,
    replicant_group_ids: Vec<String>,
    tags_json: serde_json::Value,
    embedding: Option<Vector>,
}

#[derive(sqlx::FromRow)]
struct CandidateGroupRow {
    project_id: String,
    name: String,
}

#[derive(sqlx::FromRow)]
struct PeerClassifyRow {
    id: String,
    name: String,
    extracted_text: String,
    group_ids: Vec<String>,
    tags_json: serde_json::Value,
    embedding: Option<Vector>,
}

#[derive(sqlx::FromRow)]
struct KnownTagRow {
    option_id: Uuid,
    name: String,
    color: Option<String>,
}

impl PgKbRepo {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn load_classify_input_impl(
        &self,
        user_id: &str,
        document_id: &str,
    ) -> Result<ClassifyInput, KbError> {
        let target = sqlx::query_as::<_, TargetClassifyRow>(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT
                d.id,
                rm.kb_database_id,
                d.name,
                rm.extracted_text,
                CASE
                    WHEN gm.project_id IS NULL OR gm.is_inbox_group THEN NULL
                    ELSE d."projectId"
                END AS primary_group_id,
                COALESCE((
                    SELECT ARRAY_AGG(rg.group_id ORDER BY rg.created_at ASC)
                    FROM kb_record_groups rg
                    JOIN "Project" rp ON rp.id = rg.group_id AND rp."deletedAt" IS NULL
                    WHERE rg.record_id = d.id
                      AND rg.is_primary = FALSE
                      AND (
                          rp."userId" = $1
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project' AND ea.entity_id::text = rg.group_id
                          )
                      )
                ), ARRAY[]::text[]) AS replicant_group_ids,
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
                    WHERE ep.entity_id = d.id
                      AND ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND (
                          (pd.team_id IS NULL AND pd.user_id = $1)
                          OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                      )
                ), '[]'::jsonb) AS tags_json,
                rm.embedding
            FROM "Document" d
            JOIN kb_record_meta rm ON rm.document_id = d.id
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            LEFT JOIN kb_group_meta gm ON gm.project_id = p.id
            WHERE d.id = $2
              AND d."deletedAt" IS NULL
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document' AND ea.entity_id::text = d.id
                  )
                  OR (
                      d."projectId" IS NOT NULL
                      AND (
                          (p.id IS NOT NULL AND p."userId" = $1)
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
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
                                WHERE ea.entity_type = 'project' AND ea.entity_id::text = rg.group_id
                            )
                        )
                  )
              )
            "#,
        )
        .bind(user_id)
        .bind(document_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(anyhow::Error::from)?
        .ok_or(KbError::NotFound)?;

        let candidate_group_rows = sqlx::query_as::<_, CandidateGroupRow>(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT gm.project_id, p.name
            FROM kb_group_meta gm
            JOIN "Project" p ON p.id = gm.project_id AND p."deletedAt" IS NULL
            WHERE gm.kb_database_id = $2
              AND gm.is_inbox_group = FALSE
              AND (
                  p."userId" = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'project' AND ea.entity_id::text = gm.project_id
                  )
              )
            ORDER BY p.name ASC
            "#,
        )
        .bind(user_id)
        .bind(target.kb_database_id)
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let peer_rows = sqlx::query_as::<_, PeerClassifyRow>(
            r#"
            WITH caller_sources AS (
                SELECT $1::text AS source_id
                UNION ALL
                SELECT t.team_id::text FROM team_user t WHERE t.user_id = $1
                UNION ALL
                SELECT cp.channel_id::text FROM comms_channel_participants cp
                WHERE cp.user_id = $1 AND cp.left_at IS NULL
            )
            SELECT
                d.id,
                d.name,
                left(rm.extracted_text, 1200) AS extracted_text,
                COALESCE((
                    SELECT ARRAY_AGG(DISTINCT g.gid)
                    FROM (
                        SELECT d."projectId" AS gid
                        FROM kb_group_meta gm2
                        WHERE gm2.project_id = d."projectId"
                          AND gm2.is_inbox_group = FALSE
                          AND rm.inbox_state = 'filed'
                        UNION
                        SELECT rg.group_id AS gid
                        FROM kb_record_groups rg
                        WHERE rg.record_id = d.id
                    ) g
                    WHERE g.gid IS NOT NULL
                ), ARRAY[]::text[]) AS group_ids,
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
                    WHERE ep.entity_id = d.id
                      AND ep.entity_type = 'DOCUMENT'::property_entity_type
                      AND (
                          (pd.team_id IS NULL AND pd.user_id = $1)
                          OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
                      )
                ), '[]'::jsonb) AS tags_json,
                rm.embedding
            FROM kb_record_meta rm
            JOIN "Document" d ON d.id = rm.document_id AND d."deletedAt" IS NULL
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            WHERE rm.kb_database_id = $2
              AND d.id <> $3
              AND (
                  d.owner = $1
                  OR EXISTS (
                      SELECT 1 FROM entity_access ea
                      JOIN caller_sources cs ON cs.source_id = ea.source_id
                      WHERE ea.entity_type = 'document' AND ea.entity_id::text = d.id
                  )
                  OR (
                      d."projectId" IS NOT NULL
                      AND (
                          (p.id IS NOT NULL AND p."userId" = $1)
                          OR EXISTS (
                              SELECT 1 FROM entity_access ea
                              JOIN caller_sources cs ON cs.source_id = ea.source_id
                              WHERE ea.entity_type = 'project' AND ea.entity_id::text = d."projectId"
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
                                WHERE ea.entity_type = 'project' AND ea.entity_id::text = rg.group_id
                            )
                        )
                  )
              )
            ORDER BY rm.updated_at DESC
            LIMIT 200
            "#,
        )
        .bind(user_id)
        .bind(target.kb_database_id)
        .bind(&target.id)
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        let known_tag_rows = sqlx::query_as::<_, KnownTagRow>(
            r#"
            SELECT po.id AS option_id, po.string_value AS name, po.color
            FROM property_definitions pd
            JOIN property_options po ON po.property_definition_id = pd.id
            WHERE pd.data_type = 'TAG'::property_data_type
              AND po.string_value IS NOT NULL
              AND btrim(po.string_value) <> ''
              AND (
                  (pd.team_id IS NULL AND pd.user_id = $1)
                  OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
              )
            ORDER BY pd.team_id NULLS LAST, po.display_order ASC
            LIMIT 250
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        Ok(ClassifyInput {
            record_id: target.id,
            name: target.name,
            extracted_text: target.extracted_text,
            current_primary_group_id: target.primary_group_id,
            current_replicant_group_ids: target.replicant_group_ids,
            current_tags: parse_tags_json(&target.tags_json),
            embedding: target.embedding.map(|v| v.to_vec()),
            candidate_groups: candidate_group_rows
                .into_iter()
                .map(|g| ClassifyCandidateGroup {
                    group_id: g.project_id,
                    group_name: g.name,
                })
                .collect(),
            peer_records: peer_rows
                .into_iter()
                .map(|p| ClassifyPeerRecord {
                    id: p.id,
                    name: p.name,
                    extracted_text: p.extracted_text,
                    group_ids: p.group_ids,
                    tags: parse_tags_json(&p.tags_json),
                    embedding: p.embedding.map(|v| v.to_vec()),
                })
                .collect(),
            known_tags: known_tag_rows
                .into_iter()
                .map(|t| KbTag {
                    option_id: t.option_id,
                    name: t.name,
                    color: t.color,
                })
                .collect(),
        })
    }
}
