use std::{collections::BTreeSet, sync::Arc};

use agent_correlation_core::SessionScope;
use agent_tools::{AiHost, tools_for};
use ai_toolset::action_policy::{is_listed_request, is_listed_tool};
use bots_outbound::action_modes::PgActionModes;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::PersonalBotScopes;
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
