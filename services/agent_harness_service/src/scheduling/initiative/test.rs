use std::sync::Mutex;

use ai_toolset::action_policy::{Action, ActionType};
use ai_toolset::{
    AsyncTool, RequestContext, ServiceContext, ToolAnnotated, ToolAnnotations, ToolResult,
    ToolSet as _, ToolSetError,
};
use channels_outbound::pg_channels_repo::PgChannelsRepo;
use entity_access_core::service::EntityAccessServiceImpl;
use entity_access_outbound::PgAccessRepository;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::*;

const OWNER: &str = "macro|ada@example.com";
const BOT: Uuid = Uuid::from_u128(0xB07);

fn bot() -> InitiativeBot {
    InitiativeBot {
        bot_id: BotId::new_from_uuid(BOT),
        owner: RoxUserIdStr::parse_from_str(OWNER).unwrap(),
        name: "Max".into(),
        instructions: "Keep my inbox short.".into(),
        last_day: None,
        last_proposal: None,
    }
}

#[test]
fn a_bot_looks_around_with_every_read_tool_and_no_other() {
    let tools = read_tools().unwrap();
    let names: Vec<&str> = tools.tools.keys().map(String::as_str).collect();
    assert_eq!(names, READ_TOOLS, "each exists and declares that it reads");
    assert!(tools.user_tools.is_empty());
    for name in names {
        let class = Action::tool(name, &json!({})).action_type();
        assert_eq!(class, Some(ActionType::Read), "{name}");
    }
}

macro_rules! fake_tool {
    ($name:ident, $annotations:expr) => {
        #[derive(schemars::JsonSchema, serde::Deserialize)]
        #[schemars(description = "A tool")]
        struct $name {}

        impl ToolAnnotated for $name {
            const ANNOTATIONS: ToolAnnotations = $annotations;
        }

        #[async_trait::async_trait]
        impl AsyncTool<Arc<Mutex<Vec<&'static str>>>> for $name {
            type Output = serde_json::Value;
            async fn call(
                &self,
                called: ServiceContext<Arc<Mutex<Vec<&'static str>>>>,
                _: RequestContext,
            ) -> ToolResult<Self::Output> {
                called.lock().unwrap().push(stringify!($name));
                Ok(json!({}))
            }
        }
    };
}
fake_tool!(ReadContent, ToolAnnotations::read_only("Read"));
fake_tool!(
    SendChannelMessage,
    ToolAnnotations::additive("Send a message")
);
// Listed by name, but it says that it writes.
fake_tool!(ListInboxes, ToolAnnotations::additive("Add an inbox"));

#[tokio::test]
async fn a_write_finds_no_tool_whatever_the_bot_may_do() {
    type Called = Arc<Mutex<Vec<&'static str>>>;
    let tools = only_reading(
        AsyncToolCollection::<Called>::new()
            .add_tool::<ReadContent, Called>()
            .add_tool::<SendChannelMessage, Called>()
            .add_tool::<ListInboxes, Called>(),
    );
    let called = Called::default();
    let call = |name: &'static str| {
        let request = RequestContext::new(bot().owner);
        let (tools, called) = (&tools, called.clone());
        async move { tools.try_tool_call(called, request, name, &json!({})).await }
    };
    for name in ["SendChannelMessage", "ListInboxes"] {
        let refused = call(name).await;
        assert!(matches!(refused, Err(ToolSetError::NotFound(_))), "{name}");
    }
    assert!(matches!(call("ReadContent").await, Ok(Ok(_))));
    assert_eq!(*called.lock().unwrap(), ["ReadContent"]);
}

#[test]
fn only_what_the_tags_hold_is_for_the_owner() {
    let output = "I read your mail.\n<proposals>\n1. Answer Bea.\n</proposals>\nDone.";
    assert_eq!(
        proposals(output).unwrap().as_deref(),
        Some("1. Answer Bea.")
    );
    assert_eq!(proposals("<proposals> </proposals>").unwrap(), None);
    assert!(proposals("I could not finish").is_err());
    assert!(proposals("<proposals>1. Answer").is_err());
}

#[test]
fn it_is_told_what_it_proposed_before() {
    assert_eq!(request(&bot()), INSTRUCTIONS);
    let again = InitiativeBot {
        last_proposal: Some("1. Answer Bea.".into()),
        ..bot()
    };
    assert!(request(&again).contains("<last>\n1. Answer Bea.\n</last>"));
}

#[derive(Default)]
struct Recorded(Mutex<Vec<UsageEvent>>);

impl UsageRecorder for Recorded {
    fn record(&self, event: UsageEvent) {
        self.0.lock().unwrap().push(event);
    }
}

#[test]
fn what_it_spends_is_the_bots_background_work() {
    let recorded = Arc::new(Recorded::default());
    let recorder = BackgroundOf {
        bot: bot().bot_id,
        recorder: Arc::clone(&recorded) as _,
    };
    recorder.record(UsageEvent {
        feature: AiFeature::Memory,
        user: bot().owner,
        entity: None,
        model: "claude".into(),
        amount: ai_usage_core::UsageAmount::ProviderCredits { credits: 1 },
        agent_api_key_id: None,
        agent_session_id: None,
        agent_user_id: None,
        bot_id: None,
        routine: None,
        sponsorship_hold_id: None,
    });
    let events = recorded.0.lock().unwrap();
    assert_eq!(events[0].bot_id, Some(BOT));
    assert_eq!(events[0].feature, AiFeature::BotBackground);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn proposals_are_the_bots_messages_in_its_chat_with_the_owner(pool: PgPool) {
    let rox_user = Uuid::from_u128(1);
    sqlx::query!(
        "INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)",
        rox_user,
        OWNER,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2)"#,
        OWNER,
        rox_user,
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO bots (id, kind, owner_user_id, name, handle, has_agent, personal)
         VALUES ($1, 'owned', $2, 'Max', 'max', TRUE, TRUE)",
        BOT,
        OWNER,
    )
    .execute(&pool)
    .await
    .unwrap();
    let chats = DirectChats {
        channels: PgChannelsRepo::new(pool.clone()),
        messages: Arc::new(messages_core::service::MessageService::new(
            messages_outbound::pg_message_repo::PgMessageRepository::new(pool.clone()),
            messages_core::ports::NoMessageEventPublisher,
        )),
        access: Arc::new(EntityAccessServiceImpl::new(PgAccessRepository::new(
            pool.clone(),
        ))),
    };
    chats.post(&bot(), "1. Answer Bea.").await.unwrap();
    chats.post(&bot(), "1. Move the call.").await.unwrap();
    let run = rox_uuid::generate_uuid_v7();
    let result = "**Morning brief**\n\nAll quiet.".to_owned();
    chats
        .post_quietly(&bot().owner, bot().bot_id, run, result)
        .await
        .unwrap();

    let posted = sqlx::query!(
        r#"
        SELECT message.sender_id, message.content, agent.user_id AS "owner!"
        FROM comms_messages AS message
        JOIN comms_channel_agents AS agent
          ON agent.channel_id::text = message.parent_entity_id
         AND message.parent_entity_type = 'channel' AND agent.kind = 'direct'
        WHERE agent.bot_id = $1
        ORDER BY message.created_at, message.id
        "#,
        BOT,
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let contents: Vec<&str> = posted.iter().map(|row| row.content.as_str()).collect();
    assert_eq!(
        contents,
        [
            "1. Answer Bea.",
            "1. Move the call.",
            "**Morning brief**\n\nAll quiet."
        ]
    );
    for row in &posted {
        assert_eq!(row.owner, OWNER);
        // Posted by the bot: only the owner's own message starts a turn here.
        assert_eq!(row.sender_id, bot().bot_id.into_storage_id().as_ref());
    }
}
