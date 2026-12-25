use agent_session_core::model::AgentSessionId;
use ai_admission::PinnedSessions;
use rox_uuid::Uuid;
use sqlx::PgPool;
use std::sync::Arc;

struct PgPinnedSessions {
    pool: PgPool,
}

/// Reads pins from the sessions in `pool`, for AI admission. Pass the primary:
/// a lagging replica would miss a pin its user already saw confirmed.
pub fn pg_pinned_sessions(pool: PgPool) -> Arc<dyn PinnedSessions> {
    Arc::new(PgPinnedSessions { pool })
}

#[async_trait::async_trait]
impl PinnedSessions for PgPinnedSessions {
    async fn is_pinned(&self, session: Uuid) -> Result<bool, rootcause::Report> {
        crate::postgres::processing_pinned(&self.pool, AgentSessionId::new_from_uuid(session))
            .await
            .map_err(|error| rootcause::report!(error).into_dynamic())
    }
}
