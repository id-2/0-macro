use bot_id::BotId;
use bots_core::{
    action_modes::models::Caller,
    browser_access::{Visit, models::LoginSecret},
};
use extensions::{
    compose::{
        BuiltinCatalog, Platform,
        dispatch::{HandlerCall, PackageToolHandler, ToolDispatcher, tool_entries},
    },
    domain::models::ErrorCode,
    inbound::agent_tools::ports::{self as agent_ports, PackageToolResult},
    outbound::caller_rights_pg::PgCallerRights,
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_kms::FakeKms;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::*;

mod sessions;

const BOT: BotId = BotId::new_from_uuid(Uuid::from_u128(0xb001));
const KEY: &str = "arn:aws:kms:us-east-1:000000000000:key/browser-logins";
const BROWSER_PACKAGE: &str = "rox.agent-browser";

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from("macro|bot-owner@example.com".to_owned()).unwrap()
}

/// A person with one personal bot, who installed and enabled the browser
/// extension.
async fn insert_owner_bot_and_browser_extension(pool: &PgPool) {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
            VALUES ('00000000-0000-0000-0000-00000000a001', 'owner', 'bot-owner@example.com', 'stripe');
        INSERT INTO "User" (id, email, rox_user_id)
            VALUES ('macro|bot-owner@example.com', 'bot-owner@example.com', '00000000-0000-0000-0000-00000000a001');
        INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
            VALUES ('00000000-0000-0000-0000-00000000b001', 'owned', 'Mail', 'mail', true, 'macro|bot-owner@example.com');
        INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding)
            VALUES ('00000000-0000-0000-0000-00000000b001', '', 'in-memory', 'test', 'all', false);
        INSERT INTO extension_profiles (id, user_id, name, is_default)
            VALUES ('00000000-0000-0000-0000-00000000c001', 'macro|bot-owner@example.com', 'Default', true);
        INSERT INTO extension_installs (id, profile_id, package_id, state, enabled, active_version)
            VALUES ('00000000-0000-0000-0000-00000000d001', '00000000-0000-0000-0000-00000000c001', 'rox.agent-browser', 'installed', true, '0.1.3');
        "#,
    )
    .execute(pool)
    .await
    .unwrap();
}

/// The owner signs in to `example.com` in a browser of the bot; whether the
/// login was kept, and what the bot's next browser opens with.
async fn sign_in(browsers: &BotBrowsers) -> (bool, Vec<Vec<u8>>) {
    let person = Caller {
        user: owner(),
        is_program: false,
    };
    browsers
        .access
        .add_site(&person, BOT, "example.com")
        .await
        .unwrap();
    let visit = Visit {
        host: "example.com",
        browser_session: Some("browser-1"),
        revision: 0,
    };
    let kept = browsers
        .logins
        .save(BOT, visit, &LoginSecret::new(b"cookie".to_vec()), None)
        .await
        .is_ok();
    let next = browsers.logins.load(BOT).await.unwrap();
    (
        kept,
        next.iter().map(|login| login.expose().to_vec()).collect(),
    )
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_login_is_kept_only_when_there_is_a_key_to_seal_it(pool: PgPool) {
    insert_owner_bot_and_browser_extension(&pool).await;

    let without = compose(&pool, FakeKms::new(), None).unwrap();
    assert_eq!(sign_in(&without).await, (false, Vec::new()));
    let stored = sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM bot_browser_logins"#)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 0);

    let with = compose(&pool, FakeKms::new(), Some(KEY)).unwrap();
    assert_eq!(sign_in(&with).await, (true, vec![b"cookie".to_vec()]));

    assert!(compose(&pool, FakeKms::new(), Some(" ")).is_err());
}

struct Runtime;

#[async_trait::async_trait]
impl PackageToolHandler for Runtime {
    async fn call(&self, _: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode> {
        unreachable!("the tools are only listed")
    }
}

/// The browser extension's own tools need something that runs them. An owner
/// who has the extension on gets none for any agent of theirs: a personal bot's
/// browser is listed apart from it, and only where a runtime is configured.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn no_browser_tool_is_offered_without_a_browser_runtime(pool: PgPool) {
    insert_owner_bot_and_browser_extension(&pool).await;
    let platform = Arc::new(Platform::postgres(
        pool.clone(),
        BuiltinCatalog::default(),
        Arc::new(PgCallerRights::new(pool)),
    ));
    let agent = agent_ports::Caller {
        user_id: owner(),
        kind: agent_ports::CallerKind::Program,
        session_id: None,
    };

    let offered = platform.management().package_tools(&agent).await.unwrap();
    assert!(offered.is_empty(), "{offered:?}");

    // The same install, once something runs the browser.
    let manifest = extension_manifest::decode_manifest_bytes(include_bytes!(
        "../../../../apps/web/src/extensions/rox.agent-browser/rox-extension.json"
    ))
    .unwrap();
    let entries = tool_entries(&manifest);
    let names: Vec<String> = entries
        .iter()
        .map(|entry| entry.contribution_id.clone())
        .collect();
    let allowed: Vec<String> = entries.iter().map(|entry| entry.key()).collect();
    let mut tools = ToolDispatcher::new(entries, allowed);
    for name in &names {
        assert!(tools.attach(BROWSER_PACKAGE, name, Arc::new(Runtime)));
    }
    let mut offered: Vec<String> = platform
        .management_with_tools(Arc::new(tools))
        .package_tools(&agent)
        .await
        .unwrap()
        .into_iter()
        .map(|tool| tool.contribution_id)
        .collect();
    offered.sort();
    assert_eq!(
        offered,
        [
            "browser-close",
            "browser-open",
            "browser-preview",
            "browser-read",
            "browser-request-takeover",
            "browser-run",
        ]
    );
}
