//! Tag Set persistence helpers for KB records (`properties` tables).

use std::collections::HashMap;

use std::collections::HashSet;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use kb_core::models::{KbError, KbTag, KbTagCount, TagScope, UpdateKbRecordTagsCommand};

const TAG_PALETTE: [&str; 6] = [
    "#6366F1", "#0EA5E9", "#10B981", "#F59E0B", "#EC4899", "#8B5CF6",
];

fn pick_tag_color(name: &str) -> &'static str {
    let mut sum = 0usize;
    for b in name.as_bytes() {
        sum = sum.wrapping_add(usize::from(*b));
    }
    TAG_PALETTE[sum % TAG_PALETTE.len()]
}

async fn resolve_team_id_for_record_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
) -> Result<Uuid, KbError> {
    if let Some(db_team_id) = sqlx::query_scalar!(
        r#"
        SELECT tu.team_id
        FROM kb_record_meta rm
        JOIN kb_databases kb ON kb.id = rm.kb_database_id AND kb.deleted_at IS NULL
        JOIN team_user tu ON tu.team_id::text = kb.team_id AND tu.user_id = $2
        WHERE rm.document_id = $1
        LIMIT 1
        "#,
        document_id,
        user_id
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    {
        return Ok(db_team_id);
    }

    sqlx::query_scalar!(
        r#"SELECT team_id FROM team_user WHERE user_id = $1 ORDER BY team_id ASC LIMIT 1"#,
        user_id
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    .ok_or_else(|| KbError::BadRequest("caller does not belong to a team".into()))
}

async fn resolve_tag_definition_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
    scope: TagScope,
) -> Result<Uuid, KbError> {
    match scope {
        TagScope::User => {
            if let Some(existing) = sqlx::query_scalar!(
                r#"
                SELECT id FROM property_definitions
                WHERE user_id = $1 AND data_type = 'TAG'::property_data_type
                LIMIT 1
                "#,
                user_id
            )
            .fetch_optional(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?
            {
                return Ok(existing);
            }

            let new_id = Uuid::now_v7();
            sqlx::query!(
                r#"
                INSERT INTO property_definitions (
                    id, user_id, display_name, data_type, is_multi_select, is_system
                )
                VALUES ($1, $2, 'Tags', 'TAG'::property_data_type, TRUE, FALSE)
                ON CONFLICT DO NOTHING
                "#,
                new_id,
                user_id
            )
            .execute(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;

            let resolved = sqlx::query_scalar!(
                r#"
                SELECT id FROM property_definitions
                WHERE user_id = $1 AND data_type = 'TAG'::property_data_type
                LIMIT 1
                "#,
                user_id
            )
            .fetch_one(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;
            Ok(resolved)
        }
        TagScope::Team => {
            let team_id = resolve_team_id_for_record_tx(tx, user_id, document_id).await?;

            if let Some(existing) = sqlx::query_scalar!(
                r#"
                SELECT id FROM property_definitions
                WHERE team_id = $1 AND data_type = 'TAG'::property_data_type
                LIMIT 1
                "#,
                team_id
            )
            .fetch_optional(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?
            {
                return Ok(existing);
            }

            let new_id = Uuid::now_v7();
            sqlx::query!(
                r#"
                INSERT INTO property_definitions (
                    id, team_id, display_name, data_type, is_multi_select, is_system
                )
                VALUES ($1, $2, 'Tags', 'TAG'::property_data_type, TRUE, FALSE)
                ON CONFLICT DO NOTHING
                "#,
                new_id,
                team_id
            )
            .execute(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;

            let resolved = sqlx::query_scalar!(
                r#"
                SELECT id FROM property_definitions
                WHERE team_id = $1 AND data_type = 'TAG'::property_data_type
                LIMIT 1
                "#,
                team_id
            )
            .fetch_one(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;
            Ok(resolved)
        }
    }
}

async fn ensure_tag_option_tx(
    tx: &mut Transaction<'_, Postgres>,
    def_id: Uuid,
    raw_name: &str,
) -> Result<KbTag, KbError> {
    let trimmed = raw_name.trim();
    if let Some(existing) = sqlx::query!(
        r#"
        SELECT id, string_value, color
        FROM property_options
        WHERE property_definition_id = $1
          AND lower(string_value) = lower($2)
        LIMIT 1
        "#,
        def_id,
        trimmed
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    {
        return Ok(KbTag {
            option_id: existing.id,
            name: existing.string_value.unwrap_or_else(|| trimmed.to_string()),
            color: existing.color,
        });
    }

    let next_order: i32 = sqlx::query_scalar!(
        r#"
        SELECT COALESCE(MAX(display_order), -1) + 1 AS "next_order!"
        FROM property_options
        WHERE property_definition_id = $1
        "#,
        def_id
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    let new_id = Uuid::now_v7();
    let color = pick_tag_color(trimmed);
    sqlx::query!(
        r#"
        INSERT INTO property_options (id, property_definition_id, display_order, string_value, color)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT DO NOTHING
        "#,
        new_id,
        def_id,
        next_order,
        trimmed,
        color
    )
    .execute(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    let saved = sqlx::query!(
        r#"
        SELECT id, string_value, color
        FROM property_options
        WHERE property_definition_id = $1
          AND lower(string_value) = lower($2)
        LIMIT 1
        "#,
        def_id,
        trimmed
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    Ok(KbTag {
        option_id: saved.id,
        name: saved.string_value.unwrap_or_else(|| trimmed.to_string()),
        color: saved.color,
    })
}

fn parse_option_ids(val: Option<&serde_json::Value>) -> Vec<Uuid> {
    val.and_then(|v| v.get("value"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                .collect()
        })
        .unwrap_or_default()
}

/// Fetch caller-visible applied tags (caller's personal Tag Set plus caller's teams' Tag Sets).
pub async fn fetch_document_tags_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
) -> Result<Vec<KbTag>, KbError> {
    let rows = sqlx::query!(
        r#"
        SELECT po.id AS option_id, po.string_value AS "name!", po.color
        FROM entity_properties ep
        CROSS JOIN LATERAL jsonb_array_elements_text(
            CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
        ) AS opt_id(val)
        JOIN property_definitions pd
          ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
        JOIN property_options po
          ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
        WHERE ep.entity_id = $1
          AND ep.entity_type = 'DOCUMENT'::property_entity_type
          AND (
              (pd.team_id IS NULL AND pd.user_id = $2)
              OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $2))
          )
        ORDER BY po.string_value ASC
        "#,
        document_id,
        user_id
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    Ok(rows
        .into_iter()
        .map(|r| KbTag {
            option_id: r.option_id,
            name: r.name,
            color: r.color,
        })
        .collect())
}

/// Names of the tags each document carries that `user_id` may see, by document.
pub(super) async fn fetch_tag_names_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_ids: &[String],
) -> Result<HashMap<String, Vec<String>>, KbError> {
    let rows = sqlx::query!(
        r#"
        SELECT ep.entity_id, po.string_value AS "name!"
        FROM entity_properties ep
        CROSS JOIN LATERAL jsonb_array_elements_text(
            CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
        ) AS opt_id(val)
        JOIN property_definitions pd
          ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
        JOIN property_options po
          ON po.id::text = opt_id.val AND po.property_definition_id = pd.id
        WHERE ep.entity_id = ANY($1)
          AND ep.entity_type = 'DOCUMENT'::property_entity_type
          AND (
              (pd.team_id IS NULL AND pd.user_id = $2)
              OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $2))
          )
        ORDER BY ep.entity_id ASC, po.string_value ASC
        "#,
        document_ids,
        user_id
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        names.entry(row.entity_id).or_default().push(row.name);
    }
    Ok(names)
}

async fn remove_across_accessible_definitions_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
    remove_lower: &[String],
) -> Result<(), KbError> {
    let attached = sqlx::query!(
        r#"
        SELECT ep.property_definition_id, ep.values
        FROM entity_properties ep
        JOIN property_definitions pd
          ON pd.id = ep.property_definition_id AND pd.data_type = 'TAG'::property_data_type
        WHERE ep.entity_id = $1
          AND ep.entity_type = 'DOCUMENT'::property_entity_type
          AND (
              (pd.team_id IS NULL AND pd.user_id = $2)
              OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $2))
          )
        ORDER BY ep.property_definition_id ASC
        FOR UPDATE OF ep
        "#,
        document_id,
        user_id
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?;

    for row in attached {
        let mut current_ids = parse_option_ids(row.values.as_ref());
        if current_ids.is_empty() {
            continue;
        }
        let matching_remove_ids = sqlx::query_scalar!(
            r#"
            SELECT id FROM property_options
            WHERE property_definition_id = $1
              AND lower(string_value) = ANY($2)
            "#,
            row.property_definition_id,
            remove_lower
        )
        .fetch_all(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;
        if matching_remove_ids.is_empty() {
            continue;
        }
        let remove_set: HashSet<Uuid> = matching_remove_ids.into_iter().collect();
        let before = current_ids.len();
        current_ids.retain(|id| !remove_set.contains(id));
        if current_ids.len() != before {
            let id_strings: Vec<String> = current_ids.iter().map(Uuid::to_string).collect();
            let payload = serde_json::json!({
                "type": "SelectOption",
                "value": id_strings,
            });
            sqlx::query!(
                r#"
                UPDATE entity_properties
                SET values = $3, updated_at = NOW()
                WHERE entity_id = $1
                  AND entity_type = 'DOCUMENT'::property_entity_type
                  AND property_definition_id = $2
                "#,
                document_id,
                row.property_definition_id,
                payload
            )
            .execute(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;
        }
    }
    Ok(())
}

/// Apply add/remove/set tag operations on a document inside an open transaction.
pub async fn apply_tags_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
    cmd: &UpdateKbRecordTagsCommand,
) -> Result<Vec<KbTag>, KbError> {
    let remove_lower: Vec<String> = cmd
        .remove
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    // When removal omits scope, clear matching tag names across caller's personal and accessible team Tag Sets (#26).
    if cmd.scope.is_none() && cmd.add.is_empty() && cmd.set_option_ids.is_none() {
        if !remove_lower.is_empty() {
            remove_across_accessible_definitions_tx(tx, user_id, document_id, &remove_lower)
                .await?;
        }
        return fetch_document_tags_tx(tx, user_id, document_id).await;
    }

    let scope = cmd.scope.unwrap_or(TagScope::User);
    let def_id = resolve_tag_definition_tx(tx, user_id, document_id, scope).await?;

    if !cmd.add.is_empty() || cmd.set_option_ids.is_some() {
        let ep_id = Uuid::now_v7();
        sqlx::query!(
            r#"
            INSERT INTO entity_properties (id, entity_id, entity_type, property_definition_id, values)
            VALUES (
                $1, $2, 'DOCUMENT'::property_entity_type, $3,
                jsonb_build_object('type', 'SelectOption', 'value', '[]'::jsonb)
            )
            ON CONFLICT (entity_id, entity_type, property_definition_id) DO NOTHING
            "#,
            ep_id,
            document_id,
            def_id
        )
        .execute(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;
    }

    let existing_val = sqlx::query_scalar!(
        r#"
        SELECT values
        FROM entity_properties
        WHERE entity_id = $1
          AND entity_type = 'DOCUMENT'::property_entity_type
          AND property_definition_id = $2
        FOR UPDATE
        "#,
        document_id,
        def_id
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    .flatten();

    let mut current_ids = parse_option_ids(existing_val.as_ref());

    if let Some(explicit) = &cmd.set_option_ids {
        let unique_explicit: Vec<Uuid> = {
            let mut seen = HashSet::new();
            explicit
                .iter()
                .copied()
                .filter(|id| seen.insert(*id))
                .collect()
        };
        if !unique_explicit.is_empty() {
            let valid_count: i64 = sqlx::query_scalar!(
                r#"
                SELECT COUNT(DISTINCT id) AS "cnt!"
                FROM property_options
                WHERE property_definition_id = $1
                  AND id = ANY($2)
                "#,
                def_id,
                &unique_explicit
            )
            .fetch_one(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?;
            if valid_count != unique_explicit.len() as i64 {
                return Err(KbError::BadRequest(
                    "one or more tag option IDs do not belong to the target Tag Set".into(),
                ));
            }
        }
        current_ids = unique_explicit;
    }

    if !remove_lower.is_empty() && !current_ids.is_empty() {
        let matching_remove_ids = sqlx::query_scalar!(
            r#"
            SELECT id FROM property_options
            WHERE property_definition_id = $1
              AND lower(string_value) = ANY($2)
            "#,
            def_id,
            &remove_lower
        )
        .fetch_all(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;
        let remove_set: HashSet<Uuid> = matching_remove_ids.into_iter().collect();
        current_ids.retain(|id| !remove_set.contains(id));
    }

    for tag_name in &cmd.add {
        if tag_name.trim().is_empty() {
            continue;
        }
        let option = ensure_tag_option_tx(tx, def_id, tag_name).await?;
        if !current_ids.contains(&option.option_id) {
            current_ids.push(option.option_id);
        }
    }

    let mut seen = HashSet::new();
    current_ids.retain(|id| seen.insert(*id));

    if existing_val.is_some() || !cmd.add.is_empty() || cmd.set_option_ids.is_some() {
        let id_strings: Vec<String> = current_ids.iter().map(Uuid::to_string).collect();
        let payload = serde_json::json!({
            "type": "SelectOption",
            "value": id_strings,
        });

        let ep_id = Uuid::now_v7();
        sqlx::query!(
            r#"
            INSERT INTO entity_properties (id, entity_id, entity_type, property_definition_id, values)
            VALUES ($1, $2, 'DOCUMENT'::property_entity_type, $3, $4)
            ON CONFLICT (entity_id, entity_type, property_definition_id)
            DO UPDATE SET values = EXCLUDED.values, updated_at = NOW()
            "#,
            ep_id,
            document_id,
            def_id,
            payload
        )
        .execute(&mut **tx)
        .await
        .map_err(anyhow::Error::from)?;
    }

    fetch_document_tags_tx(tx, user_id, document_id).await
}

#[derive(sqlx::FromRow)]
struct TagCountRow {
    option_id: Uuid,
    name: String,
    color: Option<String>,
    record_count: i64,
}

impl super::PgKbRepo {
    /// List all caller-visible tags applied across accessible KB records (optionally scoped to a database).
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for offline SQLx compatibility"
    )]
    pub(super) async fn list_tags_impl(
        &self,
        user_id: &str,
        database_id: Option<Uuid>,
    ) -> Result<Vec<KbTagCount>, KbError> {
        let rows = sqlx::query_as::<_, TagCountRow>(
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
                (ARRAY_AGG(po.id ORDER BY pd.team_id NULLS LAST, po.id ASC))[1] AS option_id,
                (ARRAY_AGG(po.string_value ORDER BY pd.team_id NULLS LAST, po.id ASC))[1] AS name,
                (ARRAY_AGG(po.color ORDER BY pd.team_id NULLS LAST, po.id ASC))[1] AS color,
                COUNT(DISTINCT d.id)::bigint AS record_count
            FROM kb_record_meta rm
            JOIN "Document" d ON d.id = rm.document_id AND d."deletedAt" IS NULL
            LEFT JOIN "Project" p ON p.id = d."projectId" AND p."deletedAt" IS NULL
            JOIN entity_properties ep
              ON ep.entity_id = d.id
             AND ep.entity_type = 'DOCUMENT'::property_entity_type
            CROSS JOIN LATERAL jsonb_array_elements_text(
                CASE WHEN jsonb_typeof(ep.values->'value') = 'array' THEN ep.values->'value' ELSE '[]'::jsonb END
            ) AS opt_id(val)
            JOIN property_definitions pd
              ON pd.id = ep.property_definition_id
             AND pd.data_type = 'TAG'::property_data_type
            JOIN property_options po
              ON po.id::text = opt_id.val
             AND po.property_definition_id = pd.id
             AND po.string_value IS NOT NULL
             AND btrim(po.string_value) <> ''
            WHERE ($2::uuid IS NULL OR rm.kb_database_id = $2)
              AND (
                  (pd.team_id IS NULL AND pd.user_id = $1)
                  OR (pd.team_id IS NOT NULL AND pd.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1))
              )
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
            GROUP BY lower(btrim(po.string_value))
            ORDER BY COUNT(DISTINCT d.id) DESC, lower(btrim((ARRAY_AGG(po.string_value ORDER BY pd.team_id NULLS LAST, po.id ASC))[1])) ASC
            "#,
        )
        .bind(user_id)
        .bind(database_id)
        .fetch_all(&self.pool)
        .await
        .map_err(anyhow::Error::from)?;

        Ok(rows
            .into_iter()
            .map(|r| KbTagCount {
                option_id: r.option_id,
                name: r.name,
                color: r.color,
                record_count: r.record_count,
            })
            .collect())
    }
}
