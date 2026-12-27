//! Whether a task is an agent's own, from the task's Assignees and Status.
use agent_object_access_core::{contents::AgentTasks, ports::AccessError};
use async_trait::async_trait;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use system_properties_core::model::{StatusOption, SystemPropertyKey};
use uuid::Uuid;

use crate::database_error;

/// Tasks in RoxDB.
pub struct PgAgentTasks {
    /// Where they are stored.
    pub pool: PgPool,
}

#[async_trait]
impl AgentTasks for PgAgentTasks {
    #[tracing::instrument(name = "agent_object_access.works_on", skip_all, err, fields(task_id = %task))]
    async fn works_on(&self, agent: &RoxUserIdStr<'_>, task: Uuid) -> Result<bool, AccessError> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM entity_properties assignees
                JOIN "Document" task ON task.id = assignees.entity_id
                WHERE assignees.entity_id = $1
                  AND assignees.entity_type = 'TASK'
                  AND assignees.property_definition_id = $2
                  AND assignees.values->'value'
                      @> jsonb_build_array(jsonb_build_object('entity_id', $3::text))
                  AND task."deletedAt" IS NULL
                  AND NOT EXISTS (
                      SELECT 1 FROM entity_properties status
                      WHERE status.entity_id = assignees.entity_id
                        AND status.entity_type = 'TASK'
                        AND status.property_definition_id = $4
                        AND status.values->'value' ?| $5::text[]
                  )
            ) AS "works_on!"
            "#,
            task.to_string(),
            SystemPropertyKey::ASSIGNEES_UUID,
            agent.as_ref(),
            SystemPropertyKey::STATUS_UUID,
            &[
                StatusOption::COMPLETED_UUID.to_string(),
                StatusOption::CANCELED_UUID.to_string(),
            ],
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database_error)
    }
}
