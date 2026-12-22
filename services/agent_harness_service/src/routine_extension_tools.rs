//! Extension tools in routine steps: which tools a routine's owner can name
//! now, and the tools each routine session is bound to and offered.

use std::{collections::BTreeSet, sync::Arc};

use anyhow::{Context as _, Result};
use extensions::inbound::agent_tools::{
    Caller, ExtensionManagement, SessionToolScope, SessionToolScopes, package_tool_name,
    ports::{ManagementError, codes},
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
    db: PgPool,
}

impl RoutineExtensionTools {
    pub fn new(management: Arc<dyn ExtensionManagement>, db: PgPool) -> Self {
        Self { management, db }
    }
}

#[async_trait::async_trait]
impl scheduled_action_core::ports::RoutineExtensionTools for RoutineExtensionTools {
    /// Listed as a turn lists them for the owner: only tools of installed,
    /// enabled packages whose permissions are granted.
    async fn available(&self, owner: &RoxUserIdStr<'static>) -> Result<Vec<String>> {
        let registrations = self
            .management
            .package_tools(&Caller::program(owner.clone(), None))
            .await
            .map_err(|error| {
                anyhow::anyhow!("extension tools were not listed: {}", error.code.as_str())
            })?;
        Ok(registrations
            .iter()
            .filter(|registration| registration.user_id == *owner)
            .filter_map(|registration| {
                package_tool_name(&registration.package_id, &registration.contribution_id)
            })
            .collect())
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
    /// none were; every other session all its owner's. A routine session's
    /// row and binding are written before its first turn.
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
            _ => SessionToolScope::All,
        })
    }
}
