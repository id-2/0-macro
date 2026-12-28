use std::{collections::BTreeSet, sync::Arc, time::Duration};

use agent_correlation_core::SessionScope;
use agent_egress_core::{
    approval::{ToolApproval, ToolApprovalService},
    ports::ToolApprovalAnnouncer,
};
use agent_egress_outbound::tool_approvals::{PgToolApprovalSignals, PgToolApprovalStore};
use agent_inmem_core::tool_gate::{NativeToolGate as _, NativeToolVerdict};
use agent_inmem_outbound::approval_gate::{HeldBotCalls, OwnerApprovalGate};
use agent_session_core::model::AgentSessionId;
use agent_tools::{AiHost, tools_for};
use ai_toolset::action_policy::{is_listed_request, is_listed_tool};
use bot_id::BotId;
use bots_core::action_modes::models::Caller;
use bots_outbound::{action_modes::PgActionModes, pg_bots_repo::PgBotsRepo};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use uuid::Uuid;

use super::{PersonalBotScopes, answering_action_modes, question_timing};
use crate::code_mode::SessionScopes;

/// Every tool Rox registers for any host or session has an entry in the table
/// of action types. A tool without one is asked about every time, so a new
/// tool is classified when it is added.
#[test]
fn every_registered_tool_has_a_type_of_action() {
    let mut names = BTreeSet::new();
    for host in [
        AiHost::Chat,
        AiHost::AgentSession,
        AiHost::ChannelBot,
        AiHost::Mcp,
    ] {
        let tools = tools_for(host).toolset;
        names.extend(tools.tools.keys().chain(tools.user_tools.keys()).cloned());
    }
    names.extend(crate::internal_mcp::tool_names());
    // The in-process runtime adds these to a turn itself.
    names.extend(["AskUser".to_owned(), "ReadToolResult".to_owned()]);
    let missing: Vec<_> = names.iter().filter(|name| !is_listed_tool(name)).collect();
    assert!(missing.is_empty(), "no type of action for {missing:#?}");
}

/// So has every write of the SDK, which is how a bot's code acts.
#[test]
fn every_sdk_write_has_a_type_of_action() {
    let missing: Vec<_> = code_execution_core::operations()
        .iter()
        .filter(|(_, operation)| operation.write)
        .filter(|(_, operation)| {
            let path = operation
                .path
                .split('/')
                .map(|segment| {
                    if segment.starts_with('{') {
                        "x"
                    } else {
                        segment
                    }
                })
                .collect::<Vec<_>>()
                .join("/");
            !is_listed_request(&operation.method, &path)
        })
        .map(|(key, operation)| format!("{key} {} {}", operation.method, operation.path))
        .collect();
    assert!(missing.is_empty(), "no type of action for {missing:#?}");
}

/// Every other session's code runs in the scope it had.
struct NoSend;

#[async_trait::async_trait]
impl SessionScopes for NoSend {
    async fn scope(&self, _: Uuid) -> Result<Option<SessionScope>, rootcause::Report> {
        Ok(Some(SessionScope::NoSend))
    }
}

/// Only the owner's agents on the built-in runtime are held to action modes:
/// an agent on another runtime keeps the scope its session has without them.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_personal_bots_code_runs_in_its_owners_modes(pool: PgPool) {
    let scopes = PersonalBotScopes {
        bots: PgActionModes::new(pool.clone()),
        inner: Arc::new(NoSend),
    };
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ('00000000-0000-4000-8000-000000000001', 'owner@example.com', 'owner@example.com', 'stripe_owner');
        INSERT INTO "User" (id, email, rox_user_id)
        VALUES ('macro|owner@example.com', 'owner@example.com', '00000000-0000-4000-8000-000000000001');
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    for (harness, expected) in [
        ("in-memory", SessionScope::PersonalBot),
        ("cursor", SessionScope::NoSend),
    ] {
        let id = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Bot', $2, true, 'macro|owner@example.com')",
            id,
            harness,
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES ($1, '', $2, 'claude-opus-4-5', 'all', false)",
            id,
            harness,
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, status) VALUES ($1, 'macro|owner@example.com', $1, 'test', $2, '/workspace', 'disconnected')",
            id,
            harness,
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(scopes.scope(id).await.unwrap(), Some(expected), "{harness}");
    }
}

/// Says when a call starts waiting.
#[derive(Clone, Default)]
struct Asked(Arc<tokio::sync::Notify>);

impl ToolApprovalAnnouncer for Asked {
    async fn requested(&self, _: &ToolApproval, _: &RoxUserIdStr<'static>) {
        self.0.notify_one();
    }

    async fn resolved(&self, _: &ToolApproval) {}
}

/// The owner answers in the bot's profile, not on the card in the
/// conversation: the turn goes on at once, with that answer.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_answer_in_the_bots_profile_lets_its_turn_go_on(pool: PgPool) {
    let id = Uuid::now_v7();
    let bot = BotId::new_from_uuid(id);
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ('00000000-0000-4000-8000-000000000001', 'owner@example.com', 'owner@example.com', 'stripe_owner');
        INSERT INTO "User" (id, email, rox_user_id)
        VALUES ('macro|owner@example.com', 'owner@example.com', '00000000-0000-4000-8000-000000000001');
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    for statement in [
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Bot', 'bot', true, 'macro|owner@example.com')",
        "INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES ($1, '', 'in-memory', 'claude-opus-4-5', 'all', false)",
        "INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, status, turn_action_id, turn_prompter_kind, turn_prompter) VALUES ($1, 'macro|owner@example.com', $1, 'test', 'in-memory', '/workspace', 'disconnected', $1, 'user', 'macro|owner@example.com')",
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }

    let asked = Asked::default();
    let questions = Arc::new(ToolApprovalService::with_timing(
        PgToolApprovalStore::new(pool.clone()),
        PgToolApprovalSignals::spawn(pool.clone()),
        asked.clone(),
        question_timing(),
    ));
    let modes = answering_action_modes(&pool, Arc::new(HeldBotCalls(Arc::clone(&questions))));
    let gate = OwnerApprovalGate::new(
        agent_session_outbound::postgres::PgAgentSessionRepo::new(
            pool.clone(),
            entity_registry_db_utils::OwnedEntityRegistrar::new(
                entity_registry_core::OwnerGrantPolicy::new(PgBotsRepo::new(pool.clone())),
            ),
        ),
        Arc::clone(&questions),
    )
    .with_bot_actions(modes.clone(), questions);
    let owner = RoxUserIdStr::try_from_email("owner@example.com").unwrap();
    let person = Caller {
        user: owner.clone(),
        is_program: false,
    };
    let email = serde_json::json!({
        "acting_as": "owner", "to": ["friend@example.com"], "subject": "Report", "body": "Hi",
    });

    for approve in [true, false] {
        let call = gate.check(AgentSessionId::new_from_uuid(id), "SendEmail", &email);
        let answer = async {
            asked.0.notified().await;
            let open = modes.open_requests(&person, bot).await.unwrap();
            assert_eq!(open.len(), 1);
            modes
                .answer_request(&person, bot, open[0].id, approve)
                .await
                .unwrap();
        };
        let (verdict, ()) = tokio::time::timeout(Duration::from_secs(60), async {
            tokio::join!(call, answer)
        })
        .await
        .expect("the turn goes on once its owner answered");
        if approve {
            assert_eq!(verdict, NativeToolVerdict::RunApproved(owner.clone()));
        } else {
            assert!(matches!(verdict, NativeToolVerdict::Refuse(_)));
        }
    }
}
