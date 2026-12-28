use std::sync::Arc;

use {
    calendar_events_core::mutations::CalendarMutationServiceImpl,
    calendar_events_core::service::CalendarService,
    calendar_events_outbound::google::GoogleCalendarClient,
    calendar_events_outbound::pg::PgCalendarRepository,
};
use {
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::RoxAuthJwtValidator,
};

use crate::calendar_backfill::CalendarEventBroker;
use crate::calendar_backfill_adapters::RedisCalendarRequestGate;
use crate::calendar_tokens::CalendarTokenProviderAdapter;
use crate::config::Config;
use calendar_events_outbound::gateway_refresh::GatewayCalendarRefresh;

/// JWT-validating authorization service used by the mutation routes.
pub type AuthorizationService = RoxAuthorizationServiceImpl<RoxAuthJwtValidator>;
/// Calendar grant/watch service backing the push webhook.
pub type CalendarGrantService = CalendarService<PgCalendarRepository, CalendarEventBroker>;
/// Team-sharing policy service with viewer refresh notifications.
pub type CalendarTeamSvc = calendar_events_core::team::CalendarTeamServiceImpl<
    calendar_events_outbound::pg_team::PgCalendarTeamRepository,
    GatewayCalendarRefresh,
>;
/// Personal calendar sharing and public calendar link service.
pub type CalendarSharingSvc = calendar_events_core::sharing::CalendarSharingServiceImpl<
    calendar_events_outbound::pg_sharing::PgCalendarSharingRepository,
>;
/// Booking policy backed by calendar services and the team directory.
pub type SchedulingService = calendar_scheduling_core::service::Service<
    calendar_scheduling_outbound::postgres::PostgresRepository,
    calendar_scheduling_outbound::rox_services::RoxCalendars<
        CalendarGrantService,
        CalendarMutationSvc,
        calendar_scheduling_outbound::meeting_links::HttpMeetingLinks,
    >,
    calendar_scheduling_outbound::rox_services::RoxDirectory<
        teams_outbound::team_repo::TeamRepositoryImpl,
    >,
>;
/// User-initiated calendar mutation service.
pub type CalendarMutationSvc = CalendarMutationServiceImpl<
    PgCalendarRepository,
    calendar_events_core::providers::CalendarProviders<
        GoogleCalendarClient<RedisCalendarRequestGate>,
        email_api_client_outbound::OutlookApiClientRepository,
        calendar_events_outbound::rox_provider::RoxCalendarProvider,
    >,
    CalendarTokenProviderAdapter,
    CalendarEventBroker,
    GatewayCalendarRefresh,
>;

/// Shared HTTP application state for the calendar service.
#[derive(Clone)]
pub struct ApiContext {
    /// Signed invocation validation and propagation.
    pub correlation: agent_correlation_inbound::CorrelationState,
    /// Resolved service configuration.
    pub config: Arc<Config>,
    /// Authorization state for authenticated mutation routes.
    pub authorization_state: RoxAuthorizationState<AuthorizationService>,
    /// Calendar grant/watch service backing the push webhook.
    pub calendar_service: Arc<CalendarGrantService>,
    /// User-initiated calendar mutation service.
    pub calendar_mutation_service: Arc<CalendarMutationSvc>,
    /// Read-only team-sharing preferences and personal availability inclusion.
    pub calendar_team_service: Arc<CalendarTeamSvc>,
    /// Personal calendar sharing and public link service.
    pub calendar_sharing_service: Arc<CalendarSharingSvc>,
    /// Personal and team scheduling service.
    pub scheduling_service: Arc<SchedulingService>,
    /// Meeting-link client minting the Macro calls new events carry.
    pub meeting_links: Arc<calendar_scheduling_outbound::meeting_links::HttpMeetingLinks>,
}
