use std::sync::{Arc, Mutex};

use bot_id::BotId;
use bots_core::{
    default_bot::DefaultBotSetup,
    models::{
        AgentChannelScope, AgentMcpServers, CreateAgentRequest, DefaultBotState, DefaultBotStatus,
        PatchBotRequest,
    },
    ports::{BotError, BotService, DefaultBots},
    service::{BotServiceDmAuthorizer, BotServiceImpl},
};
use bots_outbound::pg_bots_repo::PgBotsRepo;
use channels_core::{
    agent_dm::{AgentDirectMessages, AgentDmService},
    events::ChannelEvent,
    models::GetOrCreateChannelResponse,
    ports::{ChannelEventDispatcher, ChannelMutationErr},
};
use channels_outbound::pg_channels_repo::PgChannelsRepo;
use favorites_core::service::FavoritesServiceImpl;
use favorites_outbound::pg_favorites_repo::PgFavoritesRepo;
use harnesses_core::service::HarnessServiceImpl;
use harnesses_outbound::pg_harness_repo::PgHarnessRepo;
use hosted_runtimes_outbound::pg::PgComputerAgents;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_event_broker_core::NoopMacroEventBroker;
use rox_user_id::user_id::RoxUserIdStr;
use shared_types::user::Language;
use sqlx::PgPool;
use user_language_core::{ports::UserLanguageService, service::UserLanguageServiceImpl};
use user_language_outbound::pg_user_language_repo::PgUserLanguageRepo;

use super::{LanguageNamesDefaultBot, give_default_bot};

const USER: &str = "macro|new@example.com";

type Bots = BotServiceImpl<
    PgBotsRepo,
    NoopMacroEventBroker,
    HarnessServiceImpl<PgHarnessRepo, PgComputerAgents>,
>;

#[derive(Clone)]
struct NoEvents;

impl ChannelEventDispatcher for NoEvents {
    fn dispatch(&self, _: ChannelEvent) {}
}

/// The real direct messages, optionally failing after a set number of opens.
struct Chats {
    opens_left: Arc<Mutex<Option<usize>>>,
    inner: AgentDmService<PgChannelsRepo, BotServiceDmAuthorizer<Bots>, NoEvents>,
}

#[async_trait::async_trait]
impl AgentDirectMessages for Chats {
    async fn get_or_create(
        &self,
        user_id: RoxUserIdStr<'static>,
        bot_id: BotId,
    ) -> Result<GetOrCreateChannelResponse, ChannelMutationErr> {
        if let Some(left) = self.opens_left.lock().unwrap().as_mut() {
            if *left == 0 {
                return Err(ChannelMutationErr::Repo(anyhow::anyhow!("chats are down")));
            }
            *left -= 1;
        }
        self.inner.get_or_create(user_id, bot_id).await
    }
}

struct Setup {
    pool: PgPool,
    bots: Bots,
    chat_opens_left: Arc<Mutex<Option<usize>>>,
    default_bots: DefaultBotSetup<Bots, FavoritesServiceImpl<PgFavoritesRepo>>,
}

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(USER.to_owned()).unwrap()
}

impl Setup {
    async fn new(pool: PgPool) -> Self {
        let account = uuid::Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, 'new', 'new@example.com', 'stripe_new')",
            account,
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, 'new@example.com', $2)"#,
            USER,
            account,
        )
        .execute(&pool)
        .await
        .unwrap();

        let bots = BotServiceImpl::new(
            PgBotsRepo::new(pool.clone()),
            NoopMacroEventBroker,
            HarnessServiceImpl::new(
                PgHarnessRepo::new(pool.clone()),
                PgComputerAgents::new(pool.clone()),
            ),
        );
        let chat_opens_left = Arc::new(Mutex::new(None));
        let default_bots = DefaultBotSetup::new(
            bots.clone(),
            Arc::new(Chats {
                opens_left: chat_opens_left.clone(),
                inner: AgentDmService::new(
                    PgChannelsRepo::new(pool.clone()),
                    BotServiceDmAuthorizer(bots.clone()),
                    NoEvents,
                ),
            }),
            Arc::new(FavoritesServiceImpl::new(PgFavoritesRepo::new(
                pool.clone(),
            ))),
        );
        Self {
            pool,
            bots,
            chat_opens_left,
            default_bots,
        }
    }

    async fn ensure(&self) -> DefaultBotStatus {
        self.default_bots.ensure_default_bot(user()).await.unwrap()
    }

    fn languages(&self) -> impl UserLanguageService {
        LanguageNamesDefaultBot::new(
            UserLanguageServiceImpl::new(PgUserLanguageRepo::new(self.pool.clone())),
            Arc::new(self.bots.clone()),
        )
    }

    /// An agent as the release before the limit wrote it.
    async fn insert_old_agent(&self, handle: &str) {
        let id = rox_uuid::generate_uuid_v7();
        sqlx::query!(
            "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Old', $2, true, $3)",
            id,
            handle,
            USER,
        )
        .execute(&self.pool)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES ($1, '', 'in-memory', 'claude-opus-4-5', 'all', false)",
            id,
        )
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn bot_count(&self) -> usize {
        self.bots.list_agents(user()).await.unwrap().len()
    }

    /// How many of the user's direct chats with a bot are pinned.
    async fn pinned_chats(&self) -> i64 {
        sqlx::query_scalar!(
            r#"
            SELECT count(*) AS "count!"
            FROM comms_channel_agents chat
            JOIN favorite f ON f.entity_id = chat.channel_id::text AND f.user_id = chat.user_id
            WHERE chat.kind = 'direct' AND chat.user_id = $1 AND f.entity_type = 'channel'
            "#,
            USER,
        )
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_comes_with_a_pinned_chat_and_repeating_changes_nothing(pool: PgPool) {
    let setup = Setup::new(pool).await;

    let (first, second) = tokio::join!(setup.ensure(), setup.ensure());
    let third = setup.ensure().await;

    assert_eq!(first.state, DefaultBotState::Ready);
    assert!(first.bot_id.is_some());
    assert_eq!(first, second);
    assert_eq!(first, third);
    let agents = setup.bots.list_agents(user()).await.unwrap();
    assert_eq!(agents.len(), 1);
    assert!(agents[0].personal && agents[0].is_default);
    assert_eq!(setup.pinned_chats().await, 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_is_finished_by_a_later_call_after_its_chat_failed(pool: PgPool) {
    let setup = Setup::new(pool).await;
    *setup.chat_opens_left.lock().unwrap() = Some(0);

    let creating = setup.ensure().await;
    assert_eq!(creating.state, DefaultBotState::Creating);
    assert!(creating.bot_id.is_some());
    assert_eq!(setup.pinned_chats().await, 0);

    *setup.chat_opens_left.lock().unwrap() = None;
    let ready = setup.ensure().await;
    assert_eq!(ready.state, DefaultBotState::Ready);
    assert_eq!(ready.bot_id, creating.bot_id);
    assert_eq!(setup.bot_count().await, 1);
    assert_eq!(setup.pinned_chats().await, 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_waits_for_all_older_chats_before_pinning_any(pool: PgPool) {
    let setup = Setup::new(pool).await;
    setup.insert_old_agent("one").await;
    setup.insert_old_agent("two").await;
    *setup.chat_opens_left.lock().unwrap() = Some(1);

    assert_eq!(setup.ensure().await.state, DefaultBotState::Creating);
    assert_eq!(setup.pinned_chats().await, 0);

    *setup.chat_opens_left.lock().unwrap() = None;
    assert_eq!(setup.ensure().await.state, DefaultBotState::Ready);
    assert_eq!(setup.bot_count().await, 2);
    assert_eq!(setup.pinned_chats().await, 2);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_is_not_created_for_someone_with_old_agents(pool: PgPool) {
    let setup = Setup::new(pool).await;
    // More than the limit: the person keeps them, and this must not fail.
    for number in 0..8 {
        setup.insert_old_agent(&format!("old-{number}")).await;
    }

    let status = setup.ensure().await;

    assert_eq!(status.state, DefaultBotState::Ready);
    assert_eq!(status.bot_id, None);
    assert_eq!(setup.bot_count().await, 8);
    assert_eq!(setup.pinned_chats().await, 8);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_its_owner_deleted_stays_deleted(pool: PgPool) {
    let setup = Setup::new(pool).await;
    let bot_id = setup.ensure().await.bot_id.unwrap();
    setup.bots.delete_bot(user(), bot_id).await.unwrap();

    let status = setup.ensure().await;

    assert_eq!(status.state, DefaultBotState::Ready);
    assert_eq!(status.bot_id, None);
    assert_eq!(setup.bot_count().await, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_leaves_a_chat_its_owner_unpinned_alone(pool: PgPool) {
    let setup = Setup::new(pool).await;
    setup.ensure().await;
    sqlx::query!("DELETE FROM favorite WHERE user_id = $1", USER)
        .execute(&setup.pool)
        .await
        .unwrap();

    setup.ensure().await;

    assert_eq!(setup.pinned_chats().await, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn default_bot_takes_a_handle_the_team_does_not_use(pool: PgPool) {
    let setup = Setup::new(pool).await;
    let team_id = uuid::Uuid::new_v4();
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id) VALUES ($1, 'Platform', $2)",
        team_id,
        USER,
    )
    .execute(&setup.pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'owner')",
        USER,
        team_id,
    )
    .execute(&setup.pool)
    .await
    .unwrap();
    setup
        .bots
        .create_agent(
            user(),
            CreateAgentRequest {
                team_id: Some(team_id),
                harness_id: None,
                name: "Team assistant".to_owned(),
                handle: "assistant".to_owned(),
                description: None,
                avatar_url: None,
                instructions: String::new(),
                harness: "in-memory".to_owned(),
                default_model: "claude-sonnet-5-5".to_owned(),
                channel_scope: AgentChannelScope::All,
                channel_ids: Vec::new(),
                mcp: AgentMcpServers::OwnerConnections,
                auto_accept_permissions: None,
                is_coding: false,
            },
        )
        .await
        .unwrap();

    let bot_id = setup.ensure().await.bot_id.unwrap();

    let bot = setup.bots.get_bot(user(), bot_id).await.unwrap();
    assert_eq!(bot.handle, "assistant-2");
}

/// Records who it was asked for and always fails.
#[derive(Default)]
struct FailingDefaultBots(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl DefaultBots for FailingDefaultBots {
    async fn ensure_default_bot(
        &self,
        user_id: RoxUserIdStr<'static>,
    ) -> Result<DefaultBotStatus, BotError> {
        self.0.lock().unwrap().push(user_id.as_ref().to_owned());
        Err(BotError::Repo(anyhow::anyhow!("the database is down")))
    }
}

#[tokio::test]
async fn default_bot_failure_ends_at_the_signup_step() {
    let default_bots = FailingDefaultBots::default();

    give_default_bot(&default_bots, USER.to_owned()).await;
    give_default_bot(&default_bots, "not a user id".to_owned()).await;

    assert_eq!(*default_bots.0.lock().unwrap(), [USER]);
}

/// Signing up creates the bot before any language is known.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_first_saved_language_names_a_default_bot_nobody_changed(pool: PgPool) {
    let setup = Setup::new(pool).await;
    let languages = setup.languages();
    let bot = setup.ensure().await.bot_id.unwrap();

    let russian = Some(Language::Russian);
    languages.set_language(&user(), russian).await.unwrap();

    let named = setup.bots.get_bot(user(), bot).await.unwrap();
    assert_eq!(
        (named.name.as_str(), named.handle.as_str()),
        ("Ассистент", "assistant")
    );
    assert_eq!(languages.get_language(&user()).await.unwrap(), russian);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_default_bot_its_owner_changed_keeps_its_name(pool: PgPool) {
    let setup = Setup::new(pool).await;
    let bot = setup.ensure().await.bot_id.unwrap();
    // The name is the one it was created with: only its description changed.
    let edited = PatchBotRequest {
        name: None,
        handle: None,
        description: Some("Keeps my calendar".to_owned()),
        avatar_url: None,
        has_agent: None,
    };
    setup.bots.patch_bot(user(), bot, edited).await.unwrap();

    let languages = setup.languages();
    let russian = Some(Language::Russian);
    languages.set_language(&user(), russian).await.unwrap();

    let named = setup.bots.get_bot(user(), bot).await.unwrap();
    assert_eq!(named.name, "Assistant");
}

/// Whoever chose a language before saw the name and left it.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_later_language_renames_no_bot(pool: PgPool) {
    let setup = Setup::new(pool).await;
    let bot = setup.ensure().await.bot_id.unwrap();

    let languages = setup.languages();
    for language in [Language::English, Language::Russian] {
        let saved = languages.set_language(&user(), Some(language)).await;
        saved.unwrap();
    }

    let named = setup.bots.get_bot(user(), bot).await.unwrap();
    assert_eq!(named.name, "Assistant");
}

/// Named in the language its owner reads: their own, else their team's. The
/// handle is what people type, so it is the same for everybody.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_default_bot_is_named_in_its_owners_language(pool: PgPool) {
    let setup = Setup::new(pool).await;
    let team = uuid::Uuid::from_u128(4);
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id, language) VALUES ($1, 'Team', $2, 'ru')",
        team,
        USER,
    )
    .execute(&setup.pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'owner')",
        USER,
        team,
    )
    .execute(&setup.pool)
    .await
    .unwrap();

    let bot = setup.ensure().await.bot_id.unwrap();

    let named = sqlx::query!("SELECT name, handle FROM bots WHERE id = $1", bot.as_uuid())
        .fetch_one(&setup.pool)
        .await
        .unwrap();
    assert_eq!(
        (named.name.as_str(), named.handle.as_str()),
        ("Ассистент", "assistant")
    );
}
