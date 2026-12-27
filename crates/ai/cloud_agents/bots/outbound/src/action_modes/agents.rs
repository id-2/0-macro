//! What a write names that would start an agent.

use bot_id::BotId;
use sqlx::PgPool;
use system_properties_core::model::SystemPropertyKey;
use uuid::Uuid;

/// Whether any of `ids` is an agent of a person or a team.
pub(super) async fn any_agent(pool: &PgPool, ids: &[Uuid]) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM bots WHERE id = ANY($1) AND has_agent AND deleted_at IS NULL
        ) AS "any!"
        "#,
        ids,
    )
    .fetch_one(pool)
    .await
}

/// Whether any of `ids` is a person's chat with another agent than `bot`.
pub(super) async fn any_agent_chat(pool: &PgPool, ids: &[Uuid], bot: BotId) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM comms_channel_agents
            WHERE channel_id = ANY($1) AND kind = 'direct' AND bot_id <> $2
        ) AS "any!"
        "#,
        ids,
        bot.as_uuid(),
    )
    .fetch_one(pool)
    .await
}

/// Whether any of `ids` is a project whose assignees include an agent.
pub(super) async fn any_agent_project(pool: &PgPool, ids: &[Uuid]) -> sqlx::Result<bool> {
    let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM entity_properties
            WHERE entity_id = ANY($1)
              AND entity_type = 'INITIATIVE'
              AND property_definition_id = $2
              AND values::text LIKE '%"bot|%'
        ) AS "any!"
        "#,
        &ids,
        SystemPropertyKey::ASSIGNEES_UUID,
    )
    .fetch_one(pool)
    .await
}

/// Whether any of `ids` is a template that assigns an agent, itself or by a
/// task template its starter tasks are made from.
pub(super) async fn any_agent_template(pool: &PgPool, ids: &[Uuid]) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM project_template
            WHERE id = ANY($1)
              AND (
                  configuration::text LIKE '%"bot|%'
                  OR EXISTS (
                      SELECT 1
                      FROM jsonb_path_query(configuration, '$.**.taskTemplateId') AS named(id)
                      JOIN task_template ON task_template.id::text = named.id #>> '{}'
                      WHERE task_template.configuration::text LIKE '%"bot|%'
                  )
              )
        ) OR EXISTS (
            SELECT 1 FROM task_template
            WHERE id = ANY($1) AND configuration::text LIKE '%"bot|%'
        ) AS "any!"
        "#,
        ids,
    )
    .fetch_one(pool)
    .await
}
