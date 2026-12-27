use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use bots_core::{
    models::{
        Agent, AuthenticatedBot, Bot, BotChannel, BotChannelListCaller, BotChannelType, BotKind,
        BotOwner, BotOwnerProfile, BotToken, CreateAgentRequest, CreateBotRequest,
        CreateBotTokenRequest, CreateBotTokenResponse, CreateChannelScopedBotRequest,
        CreateChannelScopedBotResponse, DefaultBotState, DefaultBotStatus, PatchAgentRequest,
        PatchBotRequest, UpdateAgentRequest,
    },
    ports::{BotError, BotService, DefaultBots},
    proposals::{BotCaller, BotChangeGate, BotProposal, RequestedChange},
    service::BotServiceImpl,
};
use bots_inbound::axum_router::{BotsRouterState, bots_router};
use bots_outbound::pg_bots_repo::PgBotsRepo;
use entity_access_core::models::TeamRole;
use entity_access_core::service::EntityAccessServiceImpl;
use entity_access_outbound::PgAccessRepository;
use rootcause::Report;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_event_broker_core::NoopMacroEventBroker;
use rox_user_id::{
    lowercased::Lowercase,
    user_id::{RoxUserId, RoxUserIdStr},
};
use sqlx::{PgPool, Row};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tower::ServiceExt;
use uuid::Uuid;
use {
    entity_access_core::models::AccessError, entity_access_core::models::AccessLevel,
    entity_access_core::models::BotAccessScope, entity_access_core::models::BotId,
    entity_access_core::models::CallChannelInfo, entity_access_core::models::Entity,
    entity_access_core::models::EntityAccessReceipt, entity_access_core::models::EntityPermission,
    entity_access_core::models::EntityType, entity_access_core::models::MemberParticipantRole,
    entity_access_core::models::ParticipantRole as EntityParticipantRole,
    entity_access_core::models::RequiredPermission, entity_access_core::models::UserTeamInfo,
    entity_access_core::ports::EntityAccessService,
};
use {
    rox_authorization_core::models::BotActingUserClaims,
    rox_authorization_core::models::BotAuthentication, rox_authorization_core::models::BotScope,
    rox_authorization_core::models::InternalAuthConfig,
    rox_authorization_core::models::RoxAuthorizationError,
    rox_authorization_core::models::ValidatedIdentity,
    rox_authorization_core::ports::BotAuthorizer, rox_authorization_core::ports::JwtValidator,
    rox_authorization_core::ports::NoBotAuthorizer,
    rox_authorization_core::ports::NoUserApiKeyAuthorizer,
    rox_authorization_core::service::RoxAuthorizationServiceImpl,
    rox_authorization_inbound::BOT_SCOPE_HEADER, rox_authorization_inbound::BOT_TOKEN_HEADER,
    rox_authorization_inbound::RoxAuthorizationState,
};

mod program_changes;

const DEFAULT_BEARER_TOKEN: &str = "macro|bot-admin@example.com";
const INVALID_BEARER_TOKEN: &str = "invalid";
const AGENT_BEARER_PREFIX: &str = "agent:";
const ROUTINE_BEARER_PREFIX: &str = "routine:";

#[derive(Clone, Copy)]
enum TestBotMode {
    Ok,
    Unauthorized,
}

#[derive(Clone)]
struct TestBotService {
    mode: TestBotMode,
    bot_channels: Vec<BotChannel>,
    channel_bots: Vec<Bot>,
    self_bot: Option<Bot>,
    add_calls: Arc<AtomicUsize>,
    remove_calls: Arc<AtomicUsize>,
    list_bot_channels_calls: Arc<AtomicUsize>,
    list_channel_bots_calls: Arc<AtomicUsize>,
    owner_profiles: Vec<BotOwnerProfile>,
    owner_profile_calls: Arc<AtomicUsize>,
    mint_calls: Arc<AtomicUsize>,
}

impl TestBotService {
    fn new(mode: TestBotMode) -> Self {
        Self::with_bot_channels(mode, Vec::new())
    }

    fn with_self_bot(mode: TestBotMode, self_bot: Bot) -> Self {
        Self {
            self_bot: Some(self_bot),
            ..Self::new(mode)
        }
    }

    fn with_channel_bots(mode: TestBotMode, channel_bots: Vec<Bot>) -> Self {
        Self {
            channel_bots,
            ..Self::new(mode)
        }
    }

    fn with_bot_channels(mode: TestBotMode, bot_channels: Vec<BotChannel>) -> Self {
        Self {
            mode,
            bot_channels,
            channel_bots: Vec::new(),
            self_bot: None,
            add_calls: Arc::new(AtomicUsize::new(0)),
            remove_calls: Arc::new(AtomicUsize::new(0)),
            list_bot_channels_calls: Arc::new(AtomicUsize::new(0)),
            list_channel_bots_calls: Arc::new(AtomicUsize::new(0)),
            owner_profiles: Vec::new(),
            owner_profile_calls: Arc::new(AtomicUsize::new(0)),
            mint_calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn with_owner_profiles(owner_profiles: Vec<BotOwnerProfile>) -> Self {
        Self {
            owner_profiles,
            ..Self::new(TestBotMode::Ok)
        }
    }

    fn result(&self) -> Result<(), BotError> {
        match self.mode {
            TestBotMode::Ok => Ok(()),
            TestBotMode::Unauthorized => Err(BotError::Unauthorized),
        }
    }
}

impl BotChangeGate for TestBotService {
    async fn hold_for_owner(
        &self,
        _user: RoxUserIdStr<'static>,
        _caller: BotCaller,
        _change: RequestedChange<'_>,
    ) -> Result<Option<BotProposal>, BotError> {
        Ok(None)
    }
}

impl BotService for TestBotService {
    async fn create_agent(
        &self,
        _caller: RoxUserIdStr<'static>,
        _req: CreateAgentRequest,
    ) -> Result<Agent, BotError> {
        unimplemented!()
    }

    async fn update_agent(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
        _req: UpdateAgentRequest,
    ) -> Result<Agent, BotError> {
        unimplemented!()
    }

    async fn manageable_agent(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
    ) -> Result<Agent, BotError> {
        unimplemented!()
    }

    async fn patch_agent(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
        _req: PatchAgentRequest,
    ) -> Result<Agent, BotError> {
        unimplemented!()
    }

    async fn list_agents(&self, _caller: RoxUserIdStr<'static>) -> Result<Vec<Agent>, BotError> {
        unimplemented!()
    }

    async fn create_bot(
        &self,
        _caller: RoxUserIdStr<'static>,
        _req: CreateBotRequest,
    ) -> Result<Bot, BotError> {
        unimplemented!()
    }

    async fn create_channel_scoped_bot(
        &self,
        _caller: RoxUserIdStr<'static>,
        _channel_id: Uuid,
        _req: CreateChannelScopedBotRequest,
    ) -> Result<CreateChannelScopedBotResponse, BotError> {
        unimplemented!()
    }

    async fn list_bots(&self, _caller: RoxUserIdStr<'static>) -> Result<Vec<Bot>, BotError> {
        unimplemented!()
    }

    async fn get_bot(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
    ) -> Result<Bot, BotError> {
        unimplemented!()
    }

    async fn get_owner_profiles(&self, ids: &[BotId]) -> Result<Vec<BotOwnerProfile>, BotError> {
        self.owner_profile_calls.fetch_add(1, Ordering::SeqCst);
        Ok(ids
            .iter()
            .filter_map(|id| {
                self.owner_profiles
                    .iter()
                    .find(|profile| profile.id == *id)
                    .cloned()
            })
            .collect())
    }

    async fn get_self(&self, _bot_id: BotId) -> Result<Bot, BotError> {
        self.result()?;
        self.self_bot
            .clone()
            .ok_or_else(|| BotError::NotFound("bot not found".to_string()))
    }

    async fn patch_bot(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
        _req: PatchBotRequest,
    ) -> Result<Bot, BotError> {
        unimplemented!()
    }

    async fn delete_bot(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
    ) -> Result<(), BotError> {
        unimplemented!()
    }

    async fn add_bot_to_channel(
        &self,
        _access: EntityAccessReceipt<MemberParticipantRole>,
        _bot_id: BotId,
    ) -> Result<(), BotError> {
        self.add_calls.fetch_add(1, Ordering::SeqCst);
        self.result()
    }

    async fn remove_bot_from_channel(
        &self,
        _caller: RoxUserIdStr<'static>,
        _channel_id: Uuid,
        _bot_id: BotId,
    ) -> Result<(), BotError> {
        self.remove_calls.fetch_add(1, Ordering::SeqCst);
        self.result()
    }

    async fn list_bot_channels(
        &self,
        _caller: BotChannelListCaller,
        _bot_id: BotId,
    ) -> Result<Vec<BotChannel>, BotError> {
        self.list_bot_channels_calls.fetch_add(1, Ordering::SeqCst);
        self.result()?;
        Ok(self.bot_channels.clone())
    }

    async fn list_channel_bots(
        &self,
        _channel_id: Uuid,
    ) -> Result<Vec<bots_core::models::ChannelBot>, BotError> {
        self.list_channel_bots_calls.fetch_add(1, Ordering::SeqCst);
        self.result()?;
        Ok(self
            .channel_bots
            .iter()
            .cloned()
            .map(|bot| bots_core::models::ChannelBot {
                bot,
                personal: true,
            })
            .collect())
    }

    async fn create_token(
        &self,
        _caller: RoxUserIdStr<'static>,
        bot_id: BotId,
        req: CreateBotTokenRequest,
    ) -> Result<CreateBotTokenResponse, BotError> {
        self.mint_calls.fetch_add(1, Ordering::SeqCst);
        Ok(CreateBotTokenResponse {
            token: BotToken {
                id: Uuid::nil(),
                bot_id,
                token_prefix: "mbot_test".to_owned(),
                label: req.label,
                last_used_at: None,
                expires_at: None,
                revoked_at: None,
                created_at: chrono::DateTime::UNIX_EPOCH,
            },
            bearer_token: "mbot_test_secret".to_owned(),
        })
    }

    async fn list_tokens(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
    ) -> Result<Vec<BotToken>, BotError> {
        unimplemented!()
    }

    async fn revoke_token(
        &self,
        _caller: RoxUserIdStr<'static>,
        _bot_id: BotId,
        _token_id: Uuid,
    ) -> Result<(), BotError> {
        unimplemented!()
    }

    async fn channel_message_access(
        &self,
        _bot_id: BotId,
        _channel_id: Uuid,
    ) -> Result<
        entity_access_core::models::EntityAccessReceipt<messages_core::service::MessageWrite>,
        BotError,
    > {
        unimplemented!()
    }

    async fn ensure_bot_in_channel(
        &self,
        _bot_id: BotId,
        _channel_id: Uuid,
    ) -> Result<(), BotError> {
        unimplemented!()
    }

    async fn authenticate_token(&self, _token: &str) -> Result<AuthenticatedBot, BotError> {
        unimplemented!()
    }

    async fn authenticate_channel_token(
        &self,
        _channel_id: Uuid,
        _token: &str,
    ) -> Result<AuthenticatedBot, BotError> {
        unimplemented!()
    }
}

/// The bot the default-bot route answers with while it is being created.
const CREATING_BOT_ID: BotId = BotId::new_from_uuid(Uuid::from_u128(7));

/// Creates a default bot for [`DEFAULT_BEARER_TOKEN`] and nobody else.
struct TestDefaultBots;

#[async_trait::async_trait]
impl DefaultBots for TestDefaultBots {
    async fn ensure_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> Result<DefaultBotStatus, BotError> {
        if user_id.as_ref() != DEFAULT_BEARER_TOKEN {
            return Err(BotError::Unauthorized);
        }
        Ok(DefaultBotStatus {
            state: DefaultBotState::Creating,
            bot_id: Some(CREATING_BOT_ID),
        })
    }
}

#[derive(Clone, Copy)]
struct TestAccessService {
    role: EntityParticipantRole,
}

impl TestAccessService {
    const fn new(role: EntityParticipantRole) -> Self {
        Self { role }
    }
}

impl EntityAccessService for TestAccessService {
    async fn generate_entity_access_receipt<T: RequiredPermission>(
        &self,
        _user_id: &RoxUserId<Lowercase<'_>>,
        _user_org_id: Option<i64>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<EntityAccessReceipt<T>, AccessError> {
        unimplemented!()
    }

    async fn generate_bot_entity_access_receipt<T: RequiredPermission>(
        &self,
        _bot_id: BotId,
        _scope: BotAccessScope,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<EntityAccessReceipt<T>, AccessError> {
        unimplemented!()
    }

    async fn get_access_level(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<Option<AccessLevel>, AccessError> {
        unimplemented!()
    }

    async fn check_access(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
        _required_level: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        unimplemented!()
    }

    async fn check_public_access(
        &self,
        _entity_id: &str,
        _entity_type: EntityType,
        _required_level: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        unimplemented!()
    }

    async fn get_entity_permission(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
        _user_org_id: Option<i64>,
    ) -> Result<EntityPermission, AccessError> {
        Ok(EntityPermission::ChannelRole { role: self.role })
    }

    async fn get_crm_entity_permission_with_team(
        &self,
        _user_id: Option<&RoxUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<(EntityPermission, uuid::Uuid, TeamRole), AccessError> {
        unimplemented!("bots test mock does not support CRM entity access")
    }

    async fn get_users_by_entity(
        &self,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<Vec<RoxUserIdStr<'static>>, AccessError> {
        unimplemented!()
    }

    async fn get_call_channel(
        &self,
        _call_id: &Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        unimplemented!()
    }

    async fn get_call_channel_by_channel_id(
        &self,
        _channel_id: &Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        unimplemented!()
    }

    async fn get_user_team(
        &self,
        _user_id: &RoxUserId<Lowercase<'_>>,
    ) -> Result<Option<UserTeamInfo>, AccessError> {
        unimplemented!()
    }
}

#[derive(Clone, Default)]
struct FakeJwtValidator;

impl JwtValidator for FakeJwtValidator {
    fn validate_credential(
        &self,
        jwt: &str,
    ) -> Result<rox_authorization_core::models::ValidatedCredential, Report<RoxAuthorizationError>>
    {
        if jwt == INVALID_BEARER_TOKEN {
            return Err(Report::new(RoxAuthorizationError::InvalidCredentials));
        }

        // A prefix stands for a Macro API JWT signed for an agent or a
        // routine run.
        let agent = jwt.strip_prefix(AGENT_BEARER_PREFIX);
        let routine = jwt.strip_prefix(ROUTINE_BEARER_PREFIX);
        let user_id = agent.or(routine).unwrap_or(jwt);
        Ok(rox_authorization_core::models::ValidatedCredential {
            origin: if user_id == jwt {
                rox_authorization_core::models::CredentialOrigin::Session
            } else {
                rox_authorization_core::models::CredentialOrigin::RoxApiJwt
            },
            identity: ValidatedIdentity {
                agent_id: agent.map(|_| bot_id::ROX_AI_BOT_ID),
                agent_via: None,
                routine_id: routine.map(|_| Uuid::nil()),
                artifact_id: None,
                user_id: user_id.to_string(),
                fusion_user_id: "fusion-user".to_string(),
                organization_id: None,
                permissions: None,
            },
        })
    }
}

type TestAuthorizationService = RoxAuthorizationServiceImpl<FakeJwtValidator>;

fn authorization_state() -> RoxAuthorizationState<TestAuthorizationService> {
    let service = RoxAuthorizationServiceImpl::new(
        FakeJwtValidator,
        InternalAuthConfig {
            api_key: "test-internal-key".to_string(),
            default_user_id: None,
        },
        NoBotAuthorizer,
        NoUserApiKeyAuthorizer,
    );
    RoxAuthorizationState::new(Arc::new(service))
}

const SELF_BOT_TOKEN: &str = "mbot_self_test";

/// Bot authorizer accepting exactly [`SELF_BOT_TOKEN`] for the given bot.
#[derive(Clone)]
struct SelfBotAuthorizer {
    bot_id: BotId,
}

impl BotAuthorizer for SelfBotAuthorizer {
    async fn authorize_bot(
        &self,
        bot_token: &str,
        bot_scope: BotScope,
        _acting_user: Option<BotActingUserClaims>,
    ) -> Result<BotAuthentication, rootcause::Report<RoxAuthorizationError>> {
        if bot_token != SELF_BOT_TOKEN {
            return Err(Report::new(RoxAuthorizationError::InvalidCredentials));
        }
        Ok(BotAuthentication {
            bot_id: self.bot_id,
            token_id: Uuid::new_v4(),
            bot_scope,
            team_id: None,
            acting_user: None,
        })
    }
}

fn authorization_state_with_bot(bot_id: BotId) -> RoxAuthorizationState<TestAuthorizationService> {
    let service = RoxAuthorizationServiceImpl::new(
        FakeJwtValidator,
        InternalAuthConfig {
            api_key: "test-internal-key".to_string(),
            default_user_id: None,
        },
        SelfBotAuthorizer { bot_id },
        NoUserApiKeyAuthorizer,
    );
    RoxAuthorizationState::new(Arc::new(service))
}

async fn attach_default_bearer(mut request: Request<Body>) -> Request<Body> {
    request.headers_mut().insert(
        header::AUTHORIZATION,
        format!("Bearer {DEFAULT_BEARER_TOKEN}").parse().unwrap(),
    );
    request
}

fn router_without_credentials(service: TestBotService, role: EntityParticipantRole) -> Router {
    bots_router(BotsRouterState::new(
        service,
        Arc::new(TestDefaultBots),
        TestAccessService::new(role),
        authorization_state(),
    ))
}

fn router(service: TestBotService, role: EntityParticipantRole) -> Router {
    router_without_credentials(service, role)
        .layer(axum::middleware::map_request(attach_default_bearer))
}

fn real_router(pool: PgPool, user_id: &str) -> Router {
    let bot_service = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        bots_core::testing::TeamAgentHarnesses::default(),
    );
    let access_service = EntityAccessServiceImpl::new(PgAccessRepository::new(pool));
    let bearer_token = user_id.to_string();
    bots_router(BotsRouterState::new(
        bot_service,
        Arc::new(TestDefaultBots),
        access_service,
        authorization_state(),
    ))
    .layer(axum::middleware::from_fn(
        move |mut request: Request<Body>, next: axum::middleware::Next| {
            let bearer_token = bearer_token.clone();
            async move {
                request.headers_mut().insert(
                    header::AUTHORIZATION,
                    format!("Bearer {bearer_token}").parse().unwrap(),
                );
                next.run(request).await
            }
        },
    ))
}

async fn insert_user(pool: &PgPool, user_id: &str) -> anyhow::Result<()> {
    let rox_user_id = Uuid::new_v4();
    let email = user_id.strip_prefix("macro|").unwrap_or(user_id);
    let stripe_customer_id = format!("stripe_{rox_user_id}");

    sqlx::query(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(rox_user_id)
    .bind(email)
    .bind(email)
    .bind(stripe_customer_id)
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO "User" (id, email, rox_user_id)
        VALUES ($1, $2, $3)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .bind(email)
    .bind(rox_user_id)
    .execute(pool)
    .await?;

    Ok(())
}

async fn insert_private_channel_with_admin(
    pool: &PgPool,
    channel_id: Uuid,
    admin_user_id: &str,
) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO comms_channels (id, name, channel_type, owner_id)
        VALUES ($1, $2, 'private'::comms_channel_type, $3)
        "#,
    )
    .bind(channel_id)
    .bind("alarms")
    .bind(admin_user_id)
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO comms_channel_participants (channel_id, user_id, role)
        VALUES ($1, $2, 'admin'::comms_participant_role)
        "#,
    )
    .bind(channel_id)
    .bind(admin_user_id)
    .execute(pool)
    .await?;

    Ok(())
}

fn rox_user_id(value: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(value.to_string()).expect("valid macro user id")
}

fn bot_channel(channel_id: Uuid) -> BotChannel {
    BotChannel {
        channel_id,
        name: Some("alarms".to_string()),
        channel_type: BotChannelType::Private,
        joined_at: chrono::Utc::now(),
    }
}

async fn read_bot_channels(response: axum::response::Response) -> Vec<BotChannel> {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&body).unwrap()
}

fn sample_self_bot(bot_id: BotId) -> Bot {
    let now = chrono::Utc::now();
    Bot {
        id: bot_id,
        kind: BotKind::Owned,
        owner: Some(BotOwner::User {
            user_id: "macro|bot-admin@example.com".to_string(),
        }),
        name: "Datadog Alerts".to_string(),
        handle: "datadog-alerts".to_string(),
        description: None,
        avatar_url: None,
        created_by: Some("macro|bot-admin@example.com".to_string()),
        created_at: now,
        updated_at: now,
        deleted_at: None,
        has_agent: false,
    }
}

/// Router whose bot authorizer accepts [`SELF_BOT_TOKEN`] for `bot_id`.
fn bot_router(service: TestBotService, bot_id: BotId) -> Router {
    bots_router(BotsRouterState::new(
        service,
        Arc::new(TestDefaultBots),
        TestAccessService::new(EntityParticipantRole::Member),
        authorization_state_with_bot(bot_id),
    ))
}

#[tokio::test]
async fn bot_reads_itself_via_bots_me() {
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let service = TestBotService::with_self_bot(TestBotMode::Ok, sample_self_bot(bot_id));
    let request = Request::builder()
        .method("GET")
        .uri("/bots/me")
        .header(BOT_TOKEN_HEADER, SELF_BOT_TOKEN)
        .header(BOT_SCOPE_HEADER, "team")
        .body(Body::empty())
        .unwrap();

    let response = bot_router(service, bot_id).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let bot: Bot = serde_json::from_slice(&body).unwrap();
    assert_eq!(bot.id, bot_id);
    assert_eq!(bot.handle, "datadog-alerts");
}

#[tokio::test]
async fn bots_me_rejects_invalid_bot_token() {
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let service = TestBotService::with_self_bot(TestBotMode::Ok, sample_self_bot(bot_id));
    let request = Request::builder()
        .method("GET")
        .uri("/bots/me")
        .header(BOT_TOKEN_HEADER, "mbot_wrong")
        .header(BOT_SCOPE_HEADER, "team")
        .body(Body::empty())
        .unwrap();

    let response = bot_router(service, bot_id).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bots_me_rejects_user_bearer_credentials() {
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let service = TestBotService::with_self_bot(TestBotMode::Ok, sample_self_bot(bot_id));
    let request = Request::builder()
        .method("GET")
        .uri("/bots/me")
        .body(Body::empty())
        .unwrap();

    // The `router` helper attaches a user Bearer token; BotOnly must reject it.
    let response = router(service, EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn channel_member_can_list_channel_bots() {
    let channel_id = Uuid::new_v4();
    let bot = sample_self_bot(BotId::new_from_uuid(Uuid::new_v4()));
    let service = TestBotService::with_channel_bots(TestBotMode::Ok, vec![bot.clone()]);
    let request = Request::builder()
        .method("GET")
        .uri(format!("/channels/{channel_id}/bots"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let bots: Vec<bots_core::models::ChannelBot> = serde_json::from_slice(&body).unwrap();
    assert_eq!(bots.len(), 1);
    assert_eq!(bots[0].bot.id, bot.id);
    assert!(bots[0].personal);
    assert_eq!(service.list_channel_bots_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn bot_owner_can_list_bot_channels_via_http() {
    let channel_id = Uuid::new_v4();
    let service = TestBotService::with_bot_channels(TestBotMode::Ok, vec![bot_channel(channel_id)]);
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("GET")
        .uri(format!("/bots/{bot_id}/channels"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let channels = read_bot_channels(response).await;
    assert_eq!(channels.len(), 1);
    assert_eq!(channels[0].channel_id, channel_id);
    assert_eq!(channels[0].name.as_deref(), Some("alarms"));
    assert_eq!(channels[0].channel_type, BotChannelType::Private);
    assert_eq!(service.list_bot_channels_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn bots_profiles_requires_credentials_without_invoking_service() {
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let service = TestBotService::with_owner_profiles(vec![BotOwnerProfile {
        id: bot_id,
        name: "Datadog Alerts".to_string(),
        avatar_url: None,
        deleted_at: None,
        owner: None,
    }]);
    let request = Request::builder()
        .method("GET")
        .uri(format!("/bots/profiles?ids={bot_id}"))
        .body(Body::empty())
        .unwrap();

    let response = router_without_credentials(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(service.owner_profile_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn bots_profiles_returns_owner_profile_json() {
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let service = TestBotService::with_owner_profiles(vec![BotOwnerProfile {
        id: bot_id,
        name: "Datadog Alerts".to_string(),
        avatar_url: None,
        deleted_at: None,
        owner: None,
    }]);
    let request = Request::builder()
        .method("GET")
        .uri(format!("/bots/profiles?ids={bot_id}"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let profiles: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        profiles,
        serde_json::json!([{
            "id": bot_id,
            "name": "Datadog Alerts",
            "avatar_url": null,
            "deleted_at": null,
            "owner": null
        }])
    );
    assert_eq!(service.owner_profile_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn bot_route_requires_credentials_without_invoking_service() {
    let service = TestBotService::new(TestBotMode::Ok);
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("GET")
        .uri(format!("/bots/{bot_id}/channels"))
        .body(Body::empty())
        .unwrap();

    let response = router_without_credentials(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(service.list_bot_channels_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn bot_listing_requires_bot_usability() {
    let service = TestBotService::new(TestBotMode::Unauthorized);
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("GET")
        .uri(format!("/bots/{bot_id}/channels"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(service.list_bot_channels_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn bot_owner_can_remove_bot_from_channel_via_bot_route_without_channel_admin() {
    let service = TestBotService::new(TestBotMode::Ok);
    let channel_id = Uuid::new_v4();
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("DELETE")
        .uri(format!("/bots/{bot_id}/channels/{channel_id}"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(service.remove_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn bot_remove_channel_requires_bot_usability() {
    let service = TestBotService::new(TestBotMode::Unauthorized);
    let channel_id = Uuid::new_v4();
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("DELETE")
        .uri(format!("/bots/{bot_id}/channels/{channel_id}"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Member)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(service.remove_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn channel_admin_still_needs_bot_usability_to_add_bot() {
    let service = TestBotService::new(TestBotMode::Unauthorized);
    let channel_id = Uuid::new_v4();
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("POST")
        .uri(format!("/channels/{channel_id}/bots"))
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({ "bot_id": bot_id }).to_string(),
        ))
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Admin)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(service.add_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn channel_admin_still_needs_bot_usability_to_remove_bot() {
    let service = TestBotService::new(TestBotMode::Unauthorized);
    let channel_id = Uuid::new_v4();
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let request = Request::builder()
        .method("DELETE")
        .uri(format!("/channels/{channel_id}/bots/{bot_id}"))
        .body(Body::empty())
        .unwrap();

    let response = router(service.clone(), EntityParticipantRole::Admin)
        .oneshot(request)
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(service.remove_calls.load(Ordering::SeqCst), 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn bot_owner_can_list_and_remove_bot_channels_via_bot_routes(
    pool: PgPool,
) -> anyhow::Result<()> {
    const BOT_OWNER_ID: &str = "macro|bot-owner@example.com";
    const CHANNEL_ADMIN_ID: &str = "macro|channel-admin@example.com";
    let channel_id = Uuid::new_v4();

    insert_user(&pool, BOT_OWNER_ID).await?;
    insert_user(&pool, CHANNEL_ADMIN_ID).await?;
    insert_private_channel_with_admin(&pool, channel_id, CHANNEL_ADMIN_ID).await?;

    let bot_service = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        bots_core::testing::TeamAgentHarnesses::default(),
    );
    let bot = bot_service
        .create_bot(
            rox_user_id(BOT_OWNER_ID),
            CreateBotRequest {
                team_id: None,
                name: "Datadog Alerts".to_string(),
                handle: "bot-route-alerts".to_string(),
                description: Some("Posts alarm notifications".to_string()),
                avatar_url: None,
                has_agent: None,
            },
        )
        .await?;

    bot_service
        .add_bot_to_channel(
            EntityAccessReceipt::try_new_authenticated_user(
                rox_user_id(BOT_OWNER_ID),
                Entity {
                    entity_id: channel_id.to_string(),
                    entity_type: EntityType::Channel,
                },
                EntityPermission::ChannelRole {
                    role: EntityParticipantRole::Member,
                },
            )
            .expect("member role satisfies channel membership"),
            bot.id,
        )
        .await?;

    let bot_principal_id = bot.id.into_storage_id().to_string();
    let router = real_router(pool.clone(), BOT_OWNER_ID);
    let list_request = Request::builder()
        .method("GET")
        .uri(format!("/bots/{}/channels", bot.id))
        .body(Body::empty())
        .unwrap();

    let list_response = router.clone().oneshot(list_request).await.unwrap();
    assert_eq!(list_response.status(), StatusCode::OK);
    let channels = read_bot_channels(list_response).await;
    assert_eq!(channels.len(), 1);
    assert_eq!(channels[0].channel_id, channel_id);
    assert_eq!(channels[0].name.as_deref(), Some("alarms"));
    assert_eq!(channels[0].channel_type, BotChannelType::Private);

    let remove_request = Request::builder()
        .method("DELETE")
        .uri(format!("/bots/{}/channels/{channel_id}", bot.id))
        .body(Body::empty())
        .unwrap();

    let remove_response = router.clone().oneshot(remove_request).await.unwrap();
    assert_eq!(remove_response.status(), StatusCode::NO_CONTENT);

    let left_at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar(
        r#"
        SELECT left_at
        FROM comms_channel_participants
        WHERE channel_id = $1 AND user_id = $2
        "#,
    )
    .bind(channel_id)
    .bind(&bot_principal_id)
    .fetch_one(&pool)
    .await?;
    assert!(left_at.is_some());

    let list_request = Request::builder()
        .method("GET")
        .uri(format!("/bots/{}/channels", bot.id))
        .body(Body::empty())
        .unwrap();

    let list_response = router.clone().oneshot(list_request).await.unwrap();
    assert_eq!(list_response.status(), StatusCode::OK);
    assert!(read_bot_channels(list_response).await.is_empty());

    let missing_remove_request = Request::builder()
        .method("DELETE")
        .uri(format!("/bots/{}/channels/{channel_id}", bot.id))
        .body(Body::empty())
        .unwrap();

    let missing_remove_response = router.oneshot(missing_remove_request).await.unwrap();
    assert_eq!(missing_remove_response.status(), StatusCode::NOT_FOUND);

    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn channel_admin_can_add_and_remove_owned_bot_via_http(pool: PgPool) -> anyhow::Result<()> {
    const ADMIN_USER_ID: &str = "macro|bot-admin@example.com";
    let channel_id = Uuid::new_v4();

    insert_user(&pool, ADMIN_USER_ID).await?;
    insert_private_channel_with_admin(&pool, channel_id, ADMIN_USER_ID).await?;

    let bot_service = BotServiceImpl::new(
        PgBotsRepo::new(pool.clone()),
        NoopMacroEventBroker,
        bots_core::testing::TeamAgentHarnesses::default(),
    );
    let bot = bot_service
        .create_bot(
            rox_user_id(ADMIN_USER_ID),
            CreateBotRequest {
                team_id: None,
                name: "Datadog Alerts".to_string(),
                handle: "datadog-alerts".to_string(),
                description: Some("Posts alarm notifications".to_string()),
                avatar_url: None,
                has_agent: None,
            },
        )
        .await?;

    let bot_principal_id = bot.id.into_storage_id().to_string();
    let router = real_router(pool.clone(), ADMIN_USER_ID);
    let add_request = Request::builder()
        .method("POST")
        .uri(format!("/channels/{channel_id}/bots"))
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({ "bot_id": bot.id }).to_string(),
        ))
        .unwrap();

    let add_response = router.clone().oneshot(add_request).await.unwrap();
    assert_eq!(add_response.status(), StatusCode::NO_CONTENT);

    let participant = sqlx::query(
        r#"
        SELECT role::text AS role, left_at
        FROM comms_channel_participants
        WHERE channel_id = $1 AND user_id = $2
        "#,
    )
    .bind(channel_id)
    .bind(&bot_principal_id)
    .fetch_one(&pool)
    .await?;

    let role: String = participant.try_get("role")?;
    let left_at: Option<chrono::DateTime<chrono::Utc>> = participant.try_get("left_at")?;
    assert_eq!(role, "member");
    assert!(left_at.is_none());

    let remove_request = Request::builder()
        .method("DELETE")
        .uri(format!("/channels/{channel_id}/bots/{}", bot.id))
        .body(Body::empty())
        .unwrap();

    let remove_response = router.oneshot(remove_request).await.unwrap();
    assert_eq!(remove_response.status(), StatusCode::NO_CONTENT);

    let participant = sqlx::query(
        r#"
        SELECT left_at
        FROM comms_channel_participants
        WHERE channel_id = $1 AND user_id = $2
        "#,
    )
    .bind(channel_id)
    .bind(bot_principal_id)
    .fetch_one(&pool)
    .await?;

    let left_at: Option<chrono::DateTime<chrono::Utc>> = participant.try_get("left_at")?;
    assert!(left_at.is_some());

    Ok(())
}

async fn read_bot(response: axum::response::Response) -> Bot {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn bot_owner_can_create_and_patch_has_agent_via_http(pool: PgPool) -> anyhow::Result<()> {
    const BOT_OWNER_ID: &str = "macro|has-agent-owner@example.com";
    insert_user(&pool, BOT_OWNER_ID).await?;
    let router = real_router(pool, BOT_OWNER_ID);

    let create_agent_request = Request::builder()
        .method("POST")
        .uri("/bots")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({
                "name": "Agent Bot",
                "handle": "agent-bot",
                "has_agent": true,
            })
            .to_string(),
        ))
        .unwrap();

    let create_agent_response = router.clone().oneshot(create_agent_request).await.unwrap();
    assert_eq!(create_agent_response.status(), StatusCode::CREATED);
    assert!(read_bot(create_agent_response).await.has_agent);

    let create_plain_request = Request::builder()
        .method("POST")
        .uri("/bots")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({
                "name": "Plain Bot",
                "handle": "plain-bot",
            })
            .to_string(),
        ))
        .unwrap();

    let create_plain_response = router.clone().oneshot(create_plain_request).await.unwrap();
    assert_eq!(create_plain_response.status(), StatusCode::CREATED);
    let plain_bot = read_bot(create_plain_response).await;
    assert!(!plain_bot.has_agent);

    let enable_request = Request::builder()
        .method("PATCH")
        .uri(format!("/bots/{}", plain_bot.id))
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({ "has_agent": true }).to_string(),
        ))
        .unwrap();

    let enable_response = router.clone().oneshot(enable_request).await.unwrap();
    assert_eq!(enable_response.status(), StatusCode::OK);
    assert!(read_bot(enable_response).await.has_agent);

    let rename_request = Request::builder()
        .method("PATCH")
        .uri(format!("/bots/{}", plain_bot.id))
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({ "name": "Renamed Bot" }).to_string(),
        ))
        .unwrap();

    let rename_response = router.clone().oneshot(rename_request).await.unwrap();
    assert_eq!(rename_response.status(), StatusCode::OK);
    let renamed_bot = read_bot(rename_response).await;
    assert_eq!(renamed_bot.name, "Renamed Bot");
    assert!(renamed_bot.has_agent);

    let disable_request = Request::builder()
        .method("PATCH")
        .uri(format!("/bots/{}", plain_bot.id))
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::json!({ "has_agent": false }).to_string(),
        ))
        .unwrap();

    let disable_response = router.oneshot(disable_request).await.unwrap();
    assert_eq!(disable_response.status(), StatusCode::OK);
    assert!(!read_bot(disable_response).await.has_agent);

    Ok(())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn patching_an_agent_changes_only_the_fields_sent(pool: PgPool) -> anyhow::Result<()> {
    const OWNER_ID: &str = "macro|agent-owner@example.com";
    insert_user(&pool, OWNER_ID).await?;
    let router = real_router(pool, OWNER_ID);

    let created = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/agents")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "name": "Web maintainer",
                        "handle": "web-maintainer",
                        "harness": "cursor",
                        "instructions": "Owns acme/web.",
                        "channel_scope": "all",
                        "default_model": "claude-sonnet",
                        "is_coding": true,
                        "auto_accept_permissions": true,
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created: serde_json::Value =
        serde_json::from_slice(&axum::body::to_bytes(created.into_body(), 1 << 20).await?)?;
    let agent_id = created["bot"]["id"].as_str().unwrap().to_string();

    let patched = router
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/agents/{agent_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({"instructions": "Ship small diffs."}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patched.status(), StatusCode::OK);
    let patched: serde_json::Value =
        serde_json::from_slice(&axum::body::to_bytes(patched.into_body(), 1 << 20).await?)?;
    assert_eq!(patched["instructions"], "Ship small diffs.");
    assert_eq!(patched["default_model"], "claude-sonnet");
    assert_eq!(patched["harness"], "cursor");
    assert_eq!(patched["is_coding"], true);
    assert_eq!(patched["auto_accept_permissions"], true);
    assert_eq!(patched["channel_scope"], "all");
    assert_eq!(patched["bot"]["name"], "Web maintainer");

    let flat_channels = router
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/agents/{agent_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({"channel_ids": [Uuid::new_v4()]}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(flat_channels.status(), StatusCode::UNPROCESSABLE_ENTITY);

    Ok(())
}

fn json_request(method: &str, uri: &str, body: serde_json::Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_personal_bots_model_is_neither_chosen_nor_shown(pool: PgPool) -> anyhow::Result<()> {
    const OWNER_ID: &str = "macro|personal-owner@example.com";
    insert_user(&pool, OWNER_ID).await?;
    let router = real_router(pool, OWNER_ID);
    let form = |name: &str, handle: &str| {
        serde_json::json!({
            "name": name,
            "handle": handle,
            "harness": "in-memory",
            "instructions": "Reads my mail.",
            "channel_scope": "all",
            "default_model": "claude-sonnet",
            "is_coding": false,
        })
    };

    let created = router
        .clone()
        .oneshot(json_request("POST", "/agents", form("Почта", "mail")))
        .await?;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = response_json(created).await;
    assert_eq!(created["bot"]["name"], "Почта");
    assert_eq!(created["personal"], true);
    assert_eq!(created["is_default"], false);
    let agent = format!("/agents/{}", created["bot"]["id"].as_str().unwrap());

    let taken = router
        .clone()
        .oneshot(json_request("POST", "/agents", form("Second", "Mail")))
        .await?;
    assert_eq!(taken.status(), StatusCode::CONFLICT);
    let reserved = router
        .clone()
        .oneshot(json_request("POST", "/agents", form("Second", "cursor")))
        .await?;
    assert_eq!(reserved.status(), StatusCode::BAD_REQUEST);

    let patched = router
        .clone()
        .oneshot(json_request(
            "PATCH",
            &agent,
            serde_json::json!({ "default_model": "claude-opus" }),
        ))
        .await?;
    assert_eq!(patched.status(), StatusCode::BAD_REQUEST);
    let replaced = router
        .clone()
        .oneshot(json_request("PUT", &agent, form("Mail", "mail")))
        .await?;
    assert_eq!(replaced.status(), StatusCode::OK);
    assert_eq!(response_json(replaced).await["bot"]["name"], "Mail");

    let listed = router
        .oneshot(json_request("GET", "/agents", serde_json::Value::Null))
        .await?;
    let listed = response_json(listed).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["default_model"], serde_json::Value::Null);
    let everything = listed.to_string();
    assert!(!everything.contains("claude") && !everything.contains("gpt"));
    Ok(())
}

#[tokio::test]
async fn asking_for_the_default_bot_reports_how_far_it_has_come() {
    let service = TestBotService::new(TestBotMode::Ok);
    let request = || {
        Request::builder()
            .method("POST")
            .uri("/bots/default")
            .body(Body::empty())
            .unwrap()
    };

    let anonymous = router_without_credentials(service.clone(), EntityParticipantRole::Member)
        .oneshot(request())
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    let creating = router(service, EntityParticipantRole::Member)
        .oneshot(request())
        .await
        .unwrap();
    assert_eq!(creating.status(), StatusCode::OK);
    assert_eq!(
        response_json(creating).await,
        serde_json::json!({ "state": "creating", "bot_id": CREATING_BOT_ID })
    );
}

fn mint_request(bot_id: BotId, bearer: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(format!("/bots/{bot_id}/tokens"))
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"label": "github-webhook"}"#))
        .unwrap()
}

async fn response_json(response: axum::response::Response) -> serde_json::Value {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn a_person_mints_a_bot_token_and_sees_its_secret() {
    let service = TestBotService::new(TestBotMode::Ok);
    let mints = service.mint_calls.clone();
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());

    let response = router_without_credentials(service, EntityParticipantRole::Owner)
        .oneshot(mint_request(bot_id, DEFAULT_BEARER_TOKEN))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(
        response_json(response).await["bearer_token"],
        "mbot_test_secret"
    );
    assert_eq!(mints.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_agents_program_cannot_mint_a_bot_token() {
    let bot_id = BotId::new_from_uuid(Uuid::new_v4());
    let agent_bearer = format!("{AGENT_BEARER_PREFIX}{DEFAULT_BEARER_TOKEN}");
    let mut code_mode = mint_request(bot_id, DEFAULT_BEARER_TOKEN);
    code_mode.headers_mut().insert(
        rox_authorization_inbound::CODE_EXECUTION_HEADER,
        "1".parse().unwrap(),
    );
    let routine_bearer = format!("{ROUTINE_BEARER_PREFIX}{DEFAULT_BEARER_TOKEN}");
    let runs = [
        (
            "an agent-attributed token",
            mint_request(bot_id, &agent_bearer),
        ),
        ("the code-mode runtime", code_mode),
        (
            "an owner-identity routine run",
            mint_request(bot_id, &routine_bearer),
        ),
    ];
    for (run, request) in runs {
        let service = TestBotService::new(TestBotMode::Ok);
        let mints = service.mint_calls.clone();
        let response = router_without_credentials(service, EntityParticipantRole::Owner)
            .oneshot(request)
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{run}");
        let body = response_json(response).await;
        assert!(
            body["message"].as_str().unwrap().contains("botCredential"),
            "{run}: {body}"
        );
        assert_eq!(mints.load(Ordering::SeqCst), 0, "{run}");
    }
}
