use std::sync::Arc;

use analytics_client::AnalyticsClient;
use axum::extract::FromRef;
use channels_outbound::{
    connection_gateway_realtime::ConnectionGatewayChannelRealtimePublisher,
    contacts_dispatcher::ContactsChannelDispatcher, notification_sender::NotificationChannelSender,
    pg_channel_reference_share_permissions::PgChannelReferenceSharePermissions,
    pg_channels_repo::PgChannelsRepo, pg_side_effect_context::PgChannelSideEffectContext,
};
use {
    channels_core::service::ChannelServiceImpl,
    channels_core::side_effects::ChannelSideEffectService,
    channels_core::side_effects::SpawnedChannelEventDispatcher,
};
use {
    contacts_core::list_writes::ListWritesGate, contacts_core::service::SqsContactsIngress,
    contacts_outbound::ingress::SqsContactsQueue,
};

/// The contacts ingress whose list-aware messages wait for `contacts-list-writes`.
pub(crate) type GatedContactsIngress = ListWritesGate<
    SqsContactsIngress<SqsContactsQueue>,
    feature_flags_outbound::FeatureFlagsClient,
>;
use entity_access_core::service::EntityAccessServiceImpl;
use entity_access_outbound::PgAccessRepository;
use foreign_entity_core::service::ForeignEntityServiceImpl;
use foreign_entity_outbound::pg_foreign_entity_repo::PgForeignEntityRepo;
use github_core::service::GithubLinkServiceImpl;
use github_outbound::github_auth_client::GithubAuthImpl;
use github_outbound::github_oauth_client::GithubOauthImpl;
use github_outbound::pg_github_repo::PgGithubRepo;
use loops_client::LoopsClient;
use notification_core::service::SqsNotificationIngress;
use notification_outbound::queue::SqsQueue;
use notification_outbound::rate_limit::RedisRateLimitAdapter;
use rate_limit_core::service::RateLimitServiceImpl;
use remote_env_var::LocalOrRemoteSecret;
use rootcause::Report;
use rox_auth::{
    InternalApiKey,
    middleware::decode_jwt::{self, JwtToken, JwtValidationArgs, ensure_access_current},
};
use rox_cache_client::RoxCache;
use rox_env::Environment;
use rox_env_var::env_var;
use shared_types::user::UserContext;
use sqlx::PgPool;
use tokio_util::task::TaskTracker;
use {
    daily_briefs_core::service::DailyBriefsServiceImpl,
    daily_briefs_outbound::pg_daily_briefs_repo::PgDailyBriefsRepo,
};
use {
    github_pull_requests_core::service::GithubPullRequestServiceImpl,
    github_pull_requests_outbound::pg_github_pull_request_repo::PgGithubPullRequestRepo,
};
use {
    gtm_invite_core::service::GtmInviteServiceImpl,
    gtm_invite_outbound::pg_gtm_invite_repo::PgGtmInviteRepo,
};
use {
    home_layouts_core::service::{HomeLayoutsServiceImpl, HomeWidgetsServiceImpl},
    home_layouts_outbound::{
        pg_home_layouts_repo::PgHomeLayoutsRepo, pg_home_widgets_repo::PgHomeWidgetsRepo,
    },
};
use {
    native_app_service_core::service::NativeAppServiceImpl,
    native_app_service_outbound::DefaultBundleFetcher,
};
use {
    referral_core::service::ReferralServiceImpl,
    referral_outbound::pg_referral_repo::PgReferralRepo,
};
use {
    roles_and_permissions_core::service::UserRolesAndPermissionsServiceImpl,
    roles_and_permissions_outbound::pgpool::RoxDB,
};
use {
    rox_authorization_core::{
        models::{
            AuthorizedUserApiKey, BotActingUserClaims, BotAuthentication, BotScope,
            HarnessAuthentication, InternalAuthConfig, InternalIdentityClaims,
            RoxAuthorizationError, ValidatedCredential,
        },
        ports::{BotAuthorizer, RoxAuthorizationService, UserApiKeyAuthorizer},
        service::RoxAuthorizationServiceImpl,
    },
    rox_authorization_inbound::RoxAuthorizationState,
    rox_authorization_outbound::RoxAuthJwtValidator,
};
use {
    rox_event_broker_core::RoxEventBrokerService,
    rox_event_broker_outbound::kafka_event_publisher::KafkaEventPublisher,
};
use {
    system_status_core::service::SystemStatusServiceImpl,
    system_status_outbound::connection_gateway_broadcaster::ConnectionGatewayStatusBroadcaster,
    system_status_outbound::pg_system_status_repo::PgSystemStatusRepo,
};
use {
    team_usage_core::service::TeamConsumptionServiceImpl,
    team_usage_core::service::TeamUsageServiceImpl,
    team_usage_outbound::pg_team_usage_repo::PgTeamUsageRepo,
};
use {
    user_language_core::service::UserLanguageServiceImpl,
    user_language_outbound::pg_user_language_repo::PgUserLanguageRepo,
    workspace_layouts_core::service::WorkspaceLayoutsServiceImpl,
    workspace_layouts_outbound::pg_workspace_layouts_repo::PgWorkspaceLayoutsRepo,
};

use crate::account_link_state::AccountLinkStateKey;
use crate::domain::microsoft::MicrosoftAuth;
use crate::service::{account_lifecycle::account_access_by_profile, signup_policy::SignupPolicy};
use cursor_api_key::cipher::CursorApiKeyCipher;

pub(crate) type NotificationIngressType = SqsNotificationIngress<SqsQueue>;
pub(crate) type ArtifactCredentialIssuerType =
    crate::domain::artifact_credentials::ArtifactCredentialIssuer<
        crate::outbound::token_subjects::PgTokenSubjects,
    >;
pub(crate) type AuthenticationEventBroker =
    RoxEventBrokerService<KafkaEventPublisher, rox_event_broker_outbound::spawner::TrackedSpawner>;

pub(crate) type ChannelServiceType = ChannelServiceImpl<
    PgChannelsRepo,
    SpawnedChannelEventDispatcher<
        ChannelSideEffectService<
            PgChannelSideEffectContext,
            ConnectionGatewayChannelRealtimePublisher,
            NotificationChannelSender<NotificationIngressType>,
            ContactsChannelDispatcher<GatedContactsIngress>,
            AuthenticationEventBroker,
        >,
    >,
    PgChannelReferenceSharePermissions<EntityAccessServiceType>,
>;

/// The AI billing service: plan allowances, prepaid credits, and overage,
/// resolved through roles + teams and collected through Stripe.
pub(crate) type AiBillingServiceType = ai_billing_core::BillingServiceImpl<
    ai_billing_outbound::RolesTeamsEntitlementSource<
        UserRolesAndPermissionsServiceImpl<RoxDB>,
        teams_outbound::team_repo::TeamRepositoryImpl,
    >,
    ai_billing_outbound::PgUsageReader,
    ai_billing_outbound::PgBillingRepo,
    ai_billing_outbound::StripePaymentGateway,
>;

pub(crate) type StripePlanGatewayType = crate::outbound::subscription_plan::StripePlanGateway<
    teams_outbound::customer_repo::CustomerRepositoryImpl,
    teams_outbound::team_repo::TeamRepositoryImpl,
>;

pub(crate) type SubscriptionStatusServiceType =
    crate::service::subscription_status::SubscriptionStatusService<
        ai_billing_outbound::RolesTeamsEntitlementSource<
            UserRolesAndPermissionsServiceImpl<RoxDB>,
            teams_outbound::team_repo::TeamRepositoryImpl,
        >,
        StripePlanGatewayType,
    >;

pub(crate) type DomainNoticeServiceType = teams_core::domain_notice::DomainNoticeServiceImpl<
    teams_outbound::colleague_directory::ContactsColleagueDirectory<
        contacts_core::list_reads::FlaggedContactReads<
            contacts_core::service::ContactsDomainService<
                contacts_outbound::repository::DbContactsRepository,
                Option<contacts_outbound::gateway::ConnectionGatewayNotifier>,
            >,
            contacts_outbound::repository::DbContactsRepository,
            feature_flags_outbound::FeatureFlagsClient,
        >,
    >,
    teams_core::join_announcement::JoinAnnouncementServiceImpl<
        teams_outbound::join_announcement_repo::JoinAnnouncementRepositoryImpl,
        NotificationIngressType,
    >,
>;

pub(crate) type TeamsServiceType = teams_outbound::sdk::TeamServiceImpl<
    teams_outbound::team_repo::TeamRepositoryImpl,
    teams_outbound::customer_repo::CustomerRepositoryImpl,
    crate::outbound::team_channels::ChannelServiceTeamChannels<ChannelServiceType>,
    UserRolesAndPermissionsServiceImpl<RoxDB>,
    NotificationIngressType,
    teams_outbound::crm_enqueuer::SqsCrmEnqueuer,
    teams_outbound::team_crm_settings_repo::TeamCrmSettingsRepositoryImpl,
    teams_outbound::team_analytics::AnalyticsClientTeamAnalytics,
    teams_outbound::contacts_enqueuer::ContactsIngressEnqueuer<GatedContactsIngress>,
    AuthenticationEventBroker,
    teams_outbound::billing_seats::BillingOpenSeatRelease<AiBillingServiceType>,
    crate::outbound::team_owned_entity_cleanup::TeamOwnedEntityCleanupAdapter<
        bots_outbound::pg_bots_repo::PgBotsRepo,
        entity_registry_core::EntityRegistryServiceImpl<
            entity_registry_outbound::pg_entity_registry_repo::PgEntityRegistryRepository,
        >,
    >,
>;

pub(crate) type RateLimiter = RateLimitServiceImpl<RedisRateLimitAdapter<redis::Client>>;

pub(crate) type InviteRewardsType = crate::outbound::invite_rewards::BillingInviteRewards<
    ai_billing_outbound::RolesTeamsEntitlementSource<
        UserRolesAndPermissionsServiceImpl<RoxDB>,
        teams_outbound::team_repo::TeamRepositoryImpl,
    >,
    ai_billing_outbound::PgCreditGrantRepo,
    ai_billing_outbound::PgCreditGrantRepo,
>;

pub(crate) type ReferralServiceType =
    ReferralServiceImpl<PgReferralRepo, InviteRewardsType, Arc<SqsNotificationIngress<SqsQueue>>>;

pub(crate) type GtmInviteServiceType = GtmInviteServiceImpl<PgGtmInviteRepo>;

pub(crate) type TeamUsageServiceType = TeamUsageServiceImpl<PgTeamUsageRepo>;
pub(crate) type TeamConsumptionServiceType = TeamConsumptionServiceImpl<PgTeamUsageRepo>;
pub(crate) type DailyBriefsServiceType = DailyBriefsServiceImpl<PgDailyBriefsRepo>;
pub(crate) type HomeLayoutsServiceType = HomeLayoutsServiceImpl<PgHomeLayoutsRepo>;
pub(crate) type HomeWidgetsServiceType = HomeWidgetsServiceImpl<PgHomeWidgetsRepo>;
pub(crate) type WorkspaceLayoutsServiceType = WorkspaceLayoutsServiceImpl<PgWorkspaceLayoutsRepo>;
pub(crate) type UserLanguageServiceType = crate::service::default_bot::LanguageNamesDefaultBot<
    UserLanguageServiceImpl<PgUserLanguageRepo>,
    BotsServiceType,
>;
pub(crate) type SystemStatusServiceType =
    SystemStatusServiceImpl<PgSystemStatusRepo, ConnectionGatewayStatusBroadcaster>;

pub(crate) type GithubLinkServiceType = GithubLinkServiceImpl<
    PgGithubRepo,
    GithubOauthImpl,
    GithubAuthImpl,
    GithubPullRequestServiceImpl<
        ForeignEntityServiceImpl<PgForeignEntityRepo>,
        PgGithubPullRequestRepo,
    >,
>;

pub(crate) type EntityAccessServiceType = EntityAccessServiceImpl<PgAccessRepository>;

/// Gives paying teams Macro computers and manages them.
pub(crate) type ComputerServiceType = hosted_runtimes_core::service::ComputerService<
    hosted_runtimes_outbound::pg::PgComputerRepo,
    crate::outbound::paid_plan::TeamPaidPlan<TeamsServiceType>,
    hosted_runtimes_core::service::SystemClock,
    hosted_runtimes_outbound::pg::PgComputerRepo,
>;

/// The authentication service's Stripe inbox consumers.
pub(crate) type StripeConsumersType = crate::outbound::stripe_consumers::StripeConsumers<
    UserRolesAndPermissionsServiceImpl<RoxDB>,
    TeamsServiceType,
    AiBillingServiceType,
    GtmInviteServiceType,
    stripe_inbox_outbound::pg::PgInbox,
    stripe_inbox_outbound::stripe_api::StripeApiReader,
>;

/// The Stripe event inbox the webhook stores into.
pub(crate) type StripeInboxType = stripe_inbox_outbound::sdk::service::InboxService<
    stripe_inbox_outbound::pg::PgInbox,
    stripe_inbox_outbound::stripe_api::StripeApiReader,
    StripeConsumersType,
>;

/// Agent teammates on the team's Macro computers.
pub(crate) type TeamAgentsServiceType = team_agents_core::service::TeamAgentServiceImpl<
    team_agents_outbound::pg_team_agents_repo::PgTeamAgentsRepo,
    team_agents_outbound::team_membership::TeamsMembership<TeamsServiceType>,
    team_agents_outbound::agent_api_keys::UserApiKeys<
        user_api_key_core::service::UserApiKeyServiceImpl<
            user_api_key_outbound::pg_user_api_keys_repo::PgUserApiKeysRepo,
        >,
    >,
    team_agents_outbound::agent_git_repos::AgentGitRepos,
    team_agents_outbound::hosted_runtimes_computers::HostedRuntimesComputers<
        hosted_runtimes_outbound::pg::PgComputerRepo,
        crate::outbound::paid_plan::TeamPaidPlan<TeamsServiceType>,
        hosted_runtimes_core::service::SystemClock,
        hosted_runtimes_outbound::pg::PgComputerRepo,
        hosted_runtimes_outbound::pg::PgComputerRepo,
    >,
    agent_credentials::rollout::PgAgentCreators,
    feature_flags_outbound::FeatureFlagsClient,
    team_agents_outbound::setup_notices::IngressSetupNotices<
        NotificationIngressType,
        team_agents_outbound::pg_team_agents_repo::PgTeamAgentsRepo,
    >,
    crate::outbound::agent_mailboxes::EmailServiceAgentMailboxes,
    crate::outbound::agent_connections::CognitionAgentConnections,
>;

/// What team admins see of an agent teammate: its mail and costs.
pub(crate) type TeamAgentOversightType = team_agents_core::oversight::AgentOversight<
    team_agents_outbound::pg_team_agents_repo::PgTeamAgentsRepo,
    feature_flags_outbound::FeatureFlagsClient,
    team_agents_outbound::email_service_mail::EmailServiceMailReader,
    team_agents_outbound::billing_model_costs::BillingAgentModelCosts<
        ai_billing_outbound::PgUsageReader,
    >,
>;

/// An agent teammate's read of its own costs.
pub(crate) type TeamAgentOwnCostsType = team_agents_core::own_costs::AgentOwnCosts<
    team_agents_outbound::pg_team_agents_repo::PgTeamAgentsRepo,
    agent_credentials::rollout::PgAgentCreators,
    feature_flags_outbound::FeatureFlagsClient,
    team_agents_outbound::billing_model_costs::BillingAgentModelCosts<
        ai_billing_outbound::PgUsageReader,
    >,
>;

/// An agent teammate's read of its owner's time zone.
pub(crate) type TeamAgentOwnerTimeZoneType = team_agents_core::owner_time_zone::AgentOwnerTimeZones<
    team_agents_outbound::pg_team_agents_repo::PgTeamAgentsRepo,
    team_agents_outbound::team_membership::TeamsMembership<TeamsServiceType>,
    agent_credentials::rollout::PgAgentCreators,
    feature_flags_outbound::FeatureFlagsClient,
    team_agents_outbound::calendar_time_zones::CalendarTimeZones<
        calendar_events_core::service::CalendarService<
            calendar_events_outbound::pg::PgCalendarRepository,
        >,
    >,
>;

/// Session authorization that additionally enforces account state (RX owner admin U8).
///
/// Cryptographic validation still happens in [`decode_jwt::handler`] via the
/// inner service, whose pure signature is unchanged. For personal-session
/// credentials this wrapper then loads the linked account and rejects the
/// request when the account is closed or suspended, or when the token's access
/// generation no longer matches the account's: a token minted before a closure
/// stays invalid after the restore, and only a newly minted token works.
/// Credentials without an account generation (API tokens, bots, harness and
/// internal callers) and profiles that were never linked to an account pass
/// through unchanged.
#[derive(Clone)]
pub(crate) struct AuthorizationService {
    inner: RoxAuthorizationServiceImpl<RoxAuthJwtValidator>,
    jwt_args: JwtValidationArgs,
    db: PgPool,
}

impl AuthorizationService {
    pub(crate) fn new(
        validator: RoxAuthJwtValidator,
        internal_auth: InternalAuthConfig,
        bot_authorizer: impl BotAuthorizer,
        user_api_key_authorizer: impl UserApiKeyAuthorizer,
        jwt_args: JwtValidationArgs,
        db: PgPool,
    ) -> Self {
        Self {
            inner: RoxAuthorizationServiceImpl::new(
                validator,
                internal_auth,
                bot_authorizer,
                user_api_key_authorizer,
            ),
            jwt_args,
            db,
        }
    }

    /// Rejects session tokens whose account is closed/suspended or whose
    /// access generation is stale. Non-session credentials and tokens the
    /// inner service rejected already pass through: the inner service owns
    /// cryptographic validation, and unlinked profiles have no generation to
    /// compare against.
    async fn reject_stale_session(&self, jwt: &str) -> Result<(), Report<RoxAuthorizationError>> {
        let claims = match decode_jwt::handler(&self.jwt_args, jwt) {
            Ok(JwtToken::RoxAccessToken(claims)) => claims,
            Ok(JwtToken::RoxApiToken(_)) => return Ok(()),
            Err(_) => return Ok(()),
        };
        let account = account_access_by_profile(&self.db, &claims.rox_user_id)
            .await
            .map_err(|error| {
                tracing::warn!(?error, "account access lookup failed during authorization");
                Report::new(RoxAuthorizationError::Unavailable)
            })?;
        let Some(account) = account else {
            tracing::debug!("no linked account for session token; allowing legacy session");
            return Ok(());
        };
        ensure_access_current(&claims, &account.status, account.access_generation).map_err(
            |error| {
                tracing::info!(
                    account_id = %account.account_id,
                    status = %account.status,
                    account_generation = account.access_generation,
                    token_generation = claims.access_generation.unwrap_or(0),
                    %error,
                    "rejecting session token for a closed, suspended or superseded account"
                );
                Report::new(RoxAuthorizationError::InvalidCredentials)
            },
        )
    }
}

impl RoxAuthorizationService for AuthorizationService {
    async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        let credential = self.inner.authorize_identity(jwt).await?;
        self.reject_stale_session(jwt).await?;
        Ok(UserContext {
            user_id: credential.identity.user_id,
            fusion_user_id: credential.identity.fusion_user_id,
            permissions: credential.identity.permissions,
            organization_id: credential.identity.organization_id,
        })
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        let credential = self.inner.authorize_identity(jwt).await?;
        self.reject_stale_session(jwt).await?;
        Ok(credential)
    }

    async fn authorize_bot(
        &self,
        bot_token: &str,
        bot_scope: BotScope,
        acting_user: Option<BotActingUserClaims>,
    ) -> Result<BotAuthentication, Report<RoxAuthorizationError>> {
        self.inner
            .authorize_bot(bot_token, bot_scope, acting_user)
            .await
    }

    async fn authorize_harness(
        &self,
        harness_token: &str,
        acting_user_claim: Option<String>,
    ) -> Result<HarnessAuthentication, Report<RoxAuthorizationError>> {
        self.inner
            .authorize_harness(harness_token, acting_user_claim)
            .await
    }

    async fn authorize_internal(
        &self,
        provided_key: &str,
        claims: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        self.inner.authorize_internal(provided_key, claims).await
    }

    async fn authorize_user_api_key(
        &self,
        api_key: &str,
    ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
        self.inner.authorize_user_api_key(api_key).await
    }
}

pub(crate) type AgentApiKeysType = agent_api_keys_core::AgentKeyService<
    agent_api_keys_outbound::PgAgentKeyRepo,
    agent_api_keys_outbound::KmsAgentKeyCipher<rox_kms::AwsKms>,
    agent_api_keys_outbound::EntitlementKeyPlans<
        ai_billing_outbound::RolesTeamsEntitlementSource<
            UserRolesAndPermissionsServiceImpl<RoxDB>,
            teams_outbound::team_repo::TeamRepositoryImpl,
        >,
    >,
>;

pub(crate) type BotsServiceType = bots_core::service::BotServiceImpl<
    bots_outbound::pg_bots_repo::PgBotsRepo,
    AuthenticationEventBroker,
    harnesses_core::service::HarnessServiceImpl<
        harnesses_outbound::pg_harness_repo::PgHarnessRepo,
        hosted_runtimes_outbound::pg::PgComputerAgents,
    >,
>;

#[derive(Clone, FromRef)]
pub(crate) struct ApiContext {
    pub db: PgPool,
    /// Who can open the owner console.
    pub admin_sources: Arc<crate::service::owner_admins::sources::AdminSources>,
    pub inbox_connections:
        Arc<email_core::inbox_entitlement::InboxConnectionService<email_outbound::EmailPgRepo>>,
    pub github_link_service: Arc<GithubLinkServiceType>,
    pub auth_client: Arc<fusionauth::FusionAuthClient>,
    pub microsoft_auth: Option<Arc<dyn MicrosoftAuth>>,
    /// Encrypts users' Cursor API keys.
    pub cursor_api_key_cipher: Arc<CursorApiKeyCipher<rox_kms::AwsKms>>,
    /// Agents' own Anthropic and OpenAI API keys.
    pub agent_api_keys: Arc<AgentApiKeysType>,
    /// Who may change an agent, for its API key.
    pub bots: Arc<BotsServiceType>,
    /// Gives a new user the personal bot they start with.
    pub default_bots: Arc<dyn bots_core::ports::DefaultBots>,
    /// Owner-bound Codex OAuth lifecycle and cloud target settings.
    pub codex_connection: Option<Arc<dyn codex_connection_core::ConnectionService>>,
    pub rox_cache_client: Arc<RoxCache>,
    /// Sign-in codes emailed after their request is answered; shutdown waits
    /// for them once the listener stops.
    pub sign_in_code_tasks: TaskTracker,
    pub stripe_client: Arc<stripe::Client>,
    pub subscription_status: Arc<SubscriptionStatusServiceType>,
    pub subscription_plan:
        Arc<crate::service::subscription_plan::PlanService<StripePlanGatewayType>>,
    pub subscription_checkout: Arc<
        crate::service::subscription_checkout::CheckoutService<
            crate::outbound::subscription_checkout::StripeCheckoutGateway<GtmInviteServiceType>,
        >,
    >,
    pub document_storage_rpc_client: Arc<document_storage_rpc::client::DocumentStorageRpcClient>,
    pub static_file_service_client: Arc<static_file_service_client::StaticFileServiceClient>,
    /// Browser-facing base URL of static files, which profile pictures use.
    pub static_file_public_url: String,
    pub user_deletion: Arc<
        crate::outbound::user_deletion::UserDeletionAdapter<
            TeamsServiceType,
            onboarding_outbound::pg_onboarding_repo::PgOnboardingRepo,
            GatedContactsIngress,
        >,
    >,
    /// Holds each mobile lead's address while its "continue on desktop"
    /// email is sent, so the address is mailed once.
    pub mobile_welcome_email_claims:
        onboarding_outbound::pg_mobile_welcome_email_claims::PgMobileWelcomeEmailClaims,
    pub email_service_client: Arc<email_outbound::EmailServiceHttpClient>,
    /// Reads connected inboxes (`email_links`).
    pub email_links: email_links_outbound::PgEmailLinks,
    pub ses_client: Arc<ses_client::Ses>,
    pub notification_ingress_service: Arc<NotificationIngressType>,
    pub sqs_client: Arc<sqs_client::SQS>,
    pub environment: Environment,
    pub signup_policy: Arc<SignupPolicy>,
    pub jwt_args: JwtValidationArgs,
    pub authorization_state: RoxAuthorizationState<AuthorizationService>,
    pub token_context: RoxApiTokenContext,
    /// Signs artifact pages' credentials for the artifact domain.
    pub artifact_credentials: Arc<ArtifactCredentialIssuerType>,
    pub internal_api_key: InternalApiKey,
    pub stripe_webhook_secret: LocalOrRemoteSecret<StripeWebhookSecretKey>,
    pub user_roles_and_permissions_service: Arc<UserRolesAndPermissionsServiceImpl<RoxDB>>, // Note: since FromRef doesn't support generics we have to specify the concrete types here
    pub teams_service: Arc<TeamsServiceType>,
    pub enterprise: Arc<crate::outbound::enterprise::EnterpriseServiceType>,
    pub domain_notice_service: Arc<DomainNoticeServiceType>,
    pub channel_service: Arc<ChannelServiceType>,
    pub entity_access_service: Arc<EntityAccessServiceType>,
    pub native_app_service: Arc<NativeAppServiceImpl<DefaultBundleFetcher>>,
    pub analytics_client: Arc<AnalyticsClient>,
    pub loops_client: Arc<LoopsClient>,
    pub referral_service: Arc<ReferralServiceType>,
    pub gtm_invite_service: Arc<GtmInviteServiceType>,
    pub user_language_service: Arc<UserLanguageServiceType>,
    pub team_usage_service: Arc<TeamUsageServiceType>,
    pub team_consumption_service: Arc<TeamConsumptionServiceType>,
    pub daily_briefs_service: Arc<DailyBriefsServiceType>,
    pub home_layouts_service: Arc<HomeLayoutsServiceType>,
    pub home_widgets_service: Arc<HomeWidgetsServiceType>,
    pub workspace_layouts_service: Arc<WorkspaceLayoutsServiceType>,
    pub system_status_service: Arc<SystemStatusServiceType>,
    pub rate_limit_service: RateLimiter,
    /// Publishes user profile events such as `user.picture_changed`.
    pub event_broker: AuthenticationEventBroker,
    /// The stripe price ids for each paid plan's seat
    pub stripe_prices: crate::api::user::stripe::StripePrices,
    /// Gives paying teams Macro computers and manages them.
    pub computer_service: Arc<ComputerServiceType>,
    /// Stores verified Stripe events for the inbox's consumers to apply.
    pub stripe_inbox: Arc<StripeInboxType>,
    /// Invites and removes agent teammates, and issues their enrollments.
    pub team_agents_service: Arc<TeamAgentsServiceType>,
    /// Team admins' read-only view of an agent teammate's mail and costs.
    pub team_agent_oversight: Arc<TeamAgentOversightType>,
    /// An agent teammate's read of its own costs.
    pub team_agent_own_costs: Arc<TeamAgentOwnCostsType>,
    /// An agent teammate's read of its owner's time zone.
    pub team_agent_owner_time_zone: Arc<TeamAgentOwnerTimeZoneType>,
    /// The address shown beside each account's name: an agent teammate's
    /// mailbox address, never its placeholder.
    pub shown_emails: Arc<
        crate::domain::shown_emails::ShownEmails<
            agent_mailbox_outbound::pg::PgAgentMailboxRepository,
        >,
    >,
    /// AI allowances, credits, and overage
    pub ai_billing_service: Arc<AiBillingServiceType>,
    /// The platform owner's changes to the plans.
    pub plan_terms: Arc<dyn ai_billing_core::PlanTermsSource>,
    /// User-specific availability for the IMAP provider in the inbox chooser.
    pub email_connection_flags: Option<feature_flags_outbound::FeatureFlagsClient>,
    /// Whether Gmail link consent requests the Google Calendar scope.
    pub calendar_scope_enabled: bool,
    /// Google's OAuth authorization endpoint, where a Gmail link sends the browser.
    pub google_authorization_url: url::Url,
    /// Signs and verifies the `state` on account-link OAuth round trips.
    pub account_link_state_key: AccountLinkStateKey,
}

env_var! {
    #[derive(Clone)]
    pub struct StripeWebhookSecretKey;
}

env_var! {
    #[derive(Clone)]
    pub struct RoxApiTokenIssuer;
}
env_var! {
    #[derive(Clone)]
    pub struct RoxApiTokenPrivateSecretKey;
}

env_var! {
    #[derive(Clone)]
    pub struct RoxApiTokenExpirySeconds;
}

#[derive(Clone)]
pub struct RoxApiTokenContext {
    /// The issuer of the macro-api-token
    pub issuer: RoxApiTokenIssuer,
    /// The macro api token private key used to sign macro-api tokens
    pub rox_api_token_private_key: LocalOrRemoteSecret<RoxApiTokenPrivateSecretKey>,
    /// The token expiry duration in seconds
    pub expiry_seconds: usize,
}

#[derive(Clone)]
pub struct TokenContext {
    /// The access token
    pub access_token: String,
    /// The refresh token
    pub refresh_token: String,
}

impl ApiContext {
    /// Builds live [`crate::service::provisioning::ProvisioningDependencies`] bound to
    /// `document_storage_service` and `channels`.
    pub(crate) fn provisioning_dependencies(
        &self,
    ) -> crate::service::provisioning::ProvisioningDependencies {
        crate::service::provisioning::ProvisioningDependencies::from_services(
            self.db.clone(),
            self.document_storage_rpc_client.clone(),
            self.channel_service.clone(),
            self.event_broker.clone(),
        )
    }

    /// Spawns an immediate scoped provisioning worker tick for `owner_id` so newly
    /// activated accounts (Passkey or SSO) get their `@rox.one` mailbox, personal
    /// calendar, personal folder, and starter docs/tasks without waiting for the
    /// 5-second background poll interval.
    pub(crate) fn spawn_provisioning_tick_for_owner(&self, owner_id: uuid::Uuid) {
        let db = self.db.clone();
        let deps = self.provisioning_dependencies();
        tokio::spawn(async move {
            let flags = crate::service::provisioning::load_provisioning_flags();
            if let Err(error) =
                crate::service::provisioning::run_provisioning_worker_tick_for_owner_with_deps(
                    &db,
                    flags,
                    chrono::Utc::now(),
                    owner_id,
                    &deps,
                )
                .await
            {
                tracing::warn!(
                    ?error,
                    %owner_id,
                    "immediate post-activation provisioning tick failed; background worker will retry"
                );
            }
        });
    }

    /// Spawns one-time post-activation human effects (team domain auto-join, active
    /// experiments enrollment, and Loops registration notice) once an account passes
    /// the unified activation gate.
    pub(crate) fn spawn_post_activation_human_effects(&self, user_profile_id: &str, email: &str) {
        crate::api::webhooks::user::create_user_webhook::spawn_domain_team_join(
            self,
            user_profile_id,
        );

        tokio::spawn({
            let db = self.db.clone();
            let user_id = user_profile_id.to_owned();
            async move {
                if let Err(error) =
                    crate::api::webhooks::user::create_user_webhook::initialize_user_experiments(
                        &db, &user_id,
                    )
                    .await
                {
                    tracing::warn!(
                        ?error,
                        "failed to initialize user experiments after activation"
                    );
                }
            }
        });

        tokio::spawn({
            let loops_client = self.loops_client.clone();
            let normalized_email = loops_client::normalize_email(email);
            let user_id = user_profile_id.to_owned();
            async move {
                let _ = loops_client
                    .send_event(
                        &normalized_email,
                        "user_registered",
                        &serde_json::json!({
                            "signupStage": "registered",
                            "hasAccount": true,
                            "source": "macro-signup",
                        }),
                        Some(&format!("user-registered-{user_id}")),
                    )
                    .await
                    .inspect_err(|error| {
                        tracing::warn!(?error, "failed to send Loops user_registered event");
                    });
            }
        });
    }
}
