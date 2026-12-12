//! Tag Set persistence helpers for KB records (`properties` tables).

use std::collections::HashSet;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::domain::models::{KbError, KbTag, TagScope, UpdateKbRecordTagsCommand};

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

async fn resolve_tag_definition_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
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
            let team_id = sqlx::query_scalar!(
                r#"SELECT team_id FROM team_user WHERE user_id = $1 LIMIT 1"#,
                user_id
            )
            .fetch_optional(&mut **tx)
            .await
            .map_err(anyhow::Error::from)?
            .ok_or_else(|| KbError::BadRequest("caller does not belong to a team".into()))?;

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

/// Fetch all applied tags across personal and team Tag Sets on a document.
pub async fn fetch_document_tags_tx(
    tx: &mut Transaction<'_, Postgres>,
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
        ORDER BY po.string_value ASC
        "#,
        document_id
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

/// Apply add/remove/set tag operations on a document inside an open transaction.
pub async fn apply_tags_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    document_id: &str,
    cmd: &UpdateKbRecordTagsCommand,
) -> Result<Vec<KbTag>, KbError> {
    let scope = cmd.scope.unwrap_or(TagScope::User);
    let def_id = resolve_tag_definition_tx(tx, user_id, scope).await?;

    let existing_val = sqlx::query_scalar!(
        r#"
        SELECT values
        FROM entity_properties
        WHERE entity_id = $1
          AND entity_type = 'DOCUMENT'::property_entity_type
          AND property_definition_id = $2
        LIMIT 1
        "#,
        document_id,
        def_id
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(anyhow::Error::from)?
    .flatten();

    let mut current_ids: Vec<Uuid> = existing_val
        .as_ref()
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok()))
                .collect()
        })
        .unwrap_or_default();

    if let Some(explicit) = &cmd.set_option_ids {
        current_ids = explicit.clone();
    }

    if !cmd.remove.is_empty() {
        let remove_lower: Vec<String> = cmd
            .remove
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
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

    fetch_document_tags_tx(tx, document_id).await
}
