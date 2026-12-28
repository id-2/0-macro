use crate::config::Config;
use axum::extract::FromRef;
use entity_access_core::service::EntityAccessServiceImpl;
use entity_access_outbound::PgAccessRepository;
use last_online_tracker_core::team_presence::TeamPresenceServiceImpl;
use last_online_tracker_inbound::LastOnlineWorker;
use last_online_tracker_outbound::{
    pg_team_seen_repo::PgTeamSeenRepo, redis::RedisLastOnlineRepo, time::DefaultTime,
};
use redis::{RedisError, aio::MultiplexedConnection};
use std::sync::Arc;
use stream_core::StreamManager;
use {
    frecency_core::services::EventIngestorImpl,
    frecency_inbound::polling_aggregator::FrecencyAggregatorWorkerHandle,
    frecency_outbound::postgres::FrecencyPgStorage,
};
use {
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::RoxAuthJwtValidator,
};

pub type AuthorizationService = RoxAuthorizationServiceImpl<RoxAuthJwtValidator>;

pub type TeamPresence = TeamPresenceServiceImpl<DefaultTime, RedisLastOnlineRepo, PgTeamSeenRepo>;

pub type EntityAccess = EntityAccessServiceImpl<PgAccessRepository>;

#[derive(Clone, FromRef)]
pub struct ApiContext {
    pub connection_manager: crate::service::connection::ConnectionManager,
    /// Decides which entities a connection may subscribe to.
    pub entity_access: Arc<EntityAccess>,
    /// Boot-unique id of this gateway instance, used to tag fanout
    /// messages and name this instance's outbound fanout channel.
    pub fanout_gateway_id: Arc<str>,
    pub frecency_ingestor_service: EventIngestorImpl<FrecencyPgStorage>,
    pub redis_client: Arc<redis::Client>,
    pub redis_connection: MultiplexedConnection,
    pub stream_manager: Arc<dyn StreamManager + Send + Sync>,
    pub last_online_worker: Arc<LastOnlineWorker>,
    /// Answers who on a team is online.
    pub team_presence: Arc<TeamPresence>,
    /// Records that people with a signed-in client connected are around,
    /// for the activity check.
    pub seen_recorder: crate::service::seen::SeenRecorder,
}

impl ApiContext {
    pub fn get_multiplexed_async_connection(&self) -> Result<MultiplexedConnection, RedisError> {
        Ok(self.redis_connection.clone())
    }
}

#[derive(Clone, FromRef)]
pub struct AppState {
    pub context: ApiContext,
    pub config: Arc<Config>,
    pub authorization_state: RoxAuthorizationState<AuthorizationService>,
    pub frecency_worker: Arc<FrecencyAggregatorWorkerHandle>,
}

impl AsRef<ApiContext> for AppState {
    fn as_ref(&self) -> &ApiContext {
        &self.context
    }
}

impl AsRef<Config> for AppState {
    fn as_ref(&self) -> &Config {
        &self.config
    }
}
