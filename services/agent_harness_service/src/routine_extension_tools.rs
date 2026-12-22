//! Extension tools in routine steps: which tools a routine's owner can name
//! now, and the tools each routine session is bound to and offered.

use std::{collections::BTreeSet, sync::Arc};

use anyhow::{Context as _, Result};
use extensions::inbound::agent_tools::{
    Caller, ExtensionManagement, HostToolDecision, SessionToolScope, SessionToolScopes,
    package_tool_name,
    ports::{ManagementError, PackageToolFacts, ToolDecision, codes},
};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

/// What a session opened by a routine is recorded as.
const ROUTINE_SOURCE: &str = "routine";

/// The owner's package tools through the extension platform, and the
/// bindings in Postgres.
#[derive(Clone)]
pub struct RoutineExtensionTools {
    management: Arc<dyn ExtensionManagement>,
    decision: Arc<dyn HostToolDecision>,
    db: PgPool,
}

impl RoutineExtensionTools {
    pub fn new(
        management: Arc<dyn ExtensionManagement>,
        decision: Arc<dyn HostToolDecision>,
        db: PgPool,
    ) -> Self {
        Self {
            management,
            decision,
            db,
        }
    }
}

#[async_trait::async_trait]
impl scheduled_action_core::ports::RoutineExtensionTools for RoutineExtensionTools {
    /// Listed as a turn lists them for the owner (installed, enabled
    /// packages), each then put to the host decision a call meets, so a tool
    /// whose permission was revoked is not available. One held for approval
    /// is: its call waits for the owner as any other.
    async fn available(&self, owner: &RoxUserIdStr<'static>) -> Result<Vec<String>> {
        let registrations = self
            .management
            .package_tools(&Caller::program(owner.clone(), None))
            .await
            .map_err(|error| {
                anyhow::anyhow!("extension tools were not listed: {}", error.code.as_str())
            })?;
        let mut available = Vec::new();
        for registration in registrations.iter().filter(|r| r.user_id == *owner) {
            let Some(name) =
                package_tool_name(&registration.package_id, &registration.contribution_id)
            else {
                continue;
            };
            let facts = PackageToolFacts {
                session_id: None,
                user_id: owner.clone(),
                profile_id: registration.profile_id,
                install_id: registration.install_id,
                contribution_id: registration.contribution_id.clone(),
                generation: registration.generation,
                authority_epoch: registration.authority_epoch,
                requires: registration.requires.clone(),
                class: registration.hint.into(),
                tool_call_id: Uuid::now_v7(),
            };
            if !matches!(
                self.decision.decide(&facts).await,
                ToolDecision::Refuse { .. }
            ) {
                available.push(name);
            }
        }
        Ok(available)
    }

    async fn bind(&self, session: Uuid, tools: &[String]) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO routine_session_extension_tools (session_id, tools)
            VALUES ($1, $2)
            ON CONFLICT (session_id) DO UPDATE SET tools = EXCLUDED.tools
            "#,
            session,
            tools,
        )
        .execute(&self.db)
        .await
        .context("could not bind a routine session's extension tools")?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl SessionToolScopes for RoutineExtensionTools {
    /// A routine session is offered only the tools bound to it, none when
    /// none were; every other session all its owner's. A session whose row
    /// can't be found is offered none.
    async fn scope(&self, session_id: Uuid) -> Result<SessionToolScope, ManagementError> {
        let row = sqlx::query!(
            r#"
            SELECT s.source, t.tools AS "tools?"
            FROM agent_session s
            LEFT JOIN routine_session_extension_tools t ON t.session_id = s.id
            WHERE s.id = $1
            "#,
            session_id,
        )
        .fetch_optional(&self.db)
        .await
        .map_err(|error| {
            tracing::warn!(?error, "could not read a session's extension tool scope");
            ManagementError::new(
                codes::HOST_UNAVAILABLE,
                "Extension tools are unavailable for this turn.",
            )
        })?;
        Ok(match row {
            Some(row) if row.source == ROUTINE_SOURCE => SessionToolScope::Only(
                row.tools
                    .unwrap_or_default()
                    .into_iter()
                    .collect::<BTreeSet<_>>(),
            ),
            Some(_) => SessionToolScope::All,
            None => SessionToolScope::Only(BTreeSet::new()),
        })
    }
}
