//! Compose rollback across imported data domains; connector grants are not data items.
use crate::cognition::api::{agent_onboarding::RollbackItems, context::ApiContext, workspace};
use anyhow::Context;
use databases_core::{
    events::{Attribution, DatabaseMacroEvent, DatabaseTrashedMetadata},
    models::DatabaseId,
};
use document_sub_type::DocumentSubType;
use documents_core::events::{DocumentDeletedMetadata, DocumentMacroEvent};
use rox_authorization_core::models::RoxUserAuthentication;
use rox_event_broker_core::RoxEventBroker;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use sqlx::{Postgres, Transaction};

pub(in crate::cognition) struct Rollback(ApiContext);

impl Rollback {
    pub(in crate::cognition) fn new(context: ApiContext) -> Self {
        Self(context)
    }
}

#[async_trait::async_trait]
impl RollbackItems for Rollback {
    async fn prepare(&self, owner: &str, run_id: Uuid) -> anyhow::Result<()> {
        workspace::prepare_rollback(&self.0, owner, run_id).await
    }

    async fn rollback(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        owner: &str,
        run_id: Uuid,
    ) -> anyhow::Result<workspace::WorkspaceRollback> {
        let user = RoxUserIdStr::parse_from_str(owner).context("invalid onboarding owner")?;
        let memory =
            memory_outbound::pg_composed_memory::rollback_onboarding_memory(tx, &user, run_id)
                .await?;
        agent_session_outbound::archive::rollback_onboarding_archives(tx, owner, run_id).await?;
        let mut result = workspace::rollback(tx, owner, run_id).await?;
        result.preserved += memory.preserved as u64;
        Ok(result)
    }

    fn notify_committed(
        &self,
        owner: &RoxUserAuthentication,
        rollback: workspace::WorkspaceRollback,
    ) {
        for item in rollback.trashed {
            let result = match item {
                workspace::TrashedWorkspaceItem::Document { id, task } => {
                    let document_id = id.to_string();
                    self.0
                        .rox_event_broker
                        .send_event(&DocumentMacroEvent::deleted(
                            document_id.clone(),
                            DocumentDeletedMetadata {
                                document_id,
                                sub_type: task.then_some(DocumentSubType::Task),
                                actor_user_id: Some(owner.rox_user_id.clone()),
                                actor: None,
                                on_behalf_of: None,
                                project_id: None,
                            },
                        ))
                }
                workspace::TrashedWorkspaceItem::Database(id) => self
                    .0
                    .rox_event_broker
                    .send_event(&DatabaseMacroEvent::trashed(DatabaseTrashedMetadata {
                        database_id: DatabaseId::from_uuid(id),
                        attribution: Some(Attribution::user(owner.rox_user_id.clone())),
                    })),
            };
            if let Err(error) = result {
                tracing::warn!(%error, "could not schedule onboarding rollback event");
            }
        }
    }
}
