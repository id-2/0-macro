use std::{pin::Pin, sync::Mutex};

use agent_session_core::{
    error::AgentSessionError,
    model::AgentSessionId,
    ports::AgentSessionRepo,
    tool_actions::{SessionActionError, SessionActionResult},
};
use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::postgres::PgAgentSessionRepo;

const OWNER: &str = "macro|owner@example.com";
const BOT: &str = "00000000-0000-0000-0000-00000000b001";
const TEAM_LIKE_BOT: &str = "00000000-0000-0000-0000-00000000b002";
const CHATTING: Uuid = Uuid::from_u128(1);
const ROUTINE: Uuid = Uuid::from_u128(2);
const IDLE: Uuid = Uuid::from_u128(3);
const OTHER_BOTS: Uuid = Uuid::from_u128(4);

/// Accepts every action but those on `refused`.
#[derive(Default)]
struct RecordedActions {
    stopped: Mutex<Vec<Uuid>>,
    refused: Option<Uuid>,
}

impl SessionActions for RecordedActions {
    fn execute(
        &self,
        user: RoxUserIdStr<'static>,
        session_id: Uuid,
        action: SessionAction,
    ) -> Pin<Box<dyn Future<Output = Result<SessionActionResult, SessionActionError>> + Send + '_>>
    {
        assert_eq!(user.as_ref(), OWNER);
        assert!(matches!(action, SessionAction::Stop));
        Box::pin(async move {
            if self.refused == Some(session_id) {
                return Err(SessionActionError::Unconfirmed);
            }
            self.stopped.lock().unwrap().push(session_id);
            Ok(SessionActionResult {
                session_id,
                message: String::new(),
                action_id: None,
                status: None,
            })
        })
    }
}

async fn seed(pool: &PgPool) {
    sqlx::raw_sql(&format!(
        r#"
        INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES
            ('{BOT}', 'owned', 'Mail', 'mail', true, '{OWNER}'),
            ('{TEAM_LIKE_BOT}', 'owned', 'Cursor', 'cursor-bot', true, '{OWNER}');
        INSERT INTO agent_configs (bot_id, instructions, harness, default_model, channel_scope, is_coding) VALUES
            ('{BOT}', '', 'in-memory', 'test', 'all', false),
            ('{TEAM_LIKE_BOT}', '', 'cursor', 'test', 'all', true);
        INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, turn_state, source) VALUES
            ('{CHATTING}', '{OWNER}', '{BOT}', 'test', 'in-memory', '/workspace', 'blocked', 'user'),
            ('{ROUTINE}', '{OWNER}', '{BOT}', 'test', 'in-memory', '/workspace', 'running', 'routine'),
            ('{IDLE}', '{OWNER}', '{BOT}', 'test', 'in-memory', '/workspace', 'idle', 'user'),
            ('{OTHER_BOTS}', '{OWNER}', '{TEAM_LIKE_BOT}', 'test', 'cursor', '/workspace', 'running', 'user');
        "#
    ))
    .execute(pool)
    .await
    .unwrap();
}

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(OWNER.to_owned()).unwrap()
}

fn bot(id: &str) -> BotId {
    BotId::new_from_uuid(id.parse().unwrap())
}

async fn stopped(
    pool: &PgPool,
    bot_id: BotId,
    runs: RunsToStop,
    refused: Option<Uuid>,
) -> (Result<(), anyhow::Error>, Vec<Uuid>) {
    let actions = Arc::new(RecordedActions {
        refused,
        ..RecordedActions::default()
    });
    let result = BotSessionRuns::new(pool.clone(), actions.clone())
        .stop(&owner(), bot_id, runs)
        .await;
    let mut stopped = actions.stopped.lock().unwrap().clone();
    stopped.sort_unstable();
    (result, stopped)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn stopping_a_bot_reaches_every_turn_under_way(pool: PgPool) {
    seed(&pool).await;

    let (result, sessions) = stopped(&pool, bot(BOT), RunsToStop::All, None).await;
    result.unwrap();
    assert_eq!(sessions, [CHATTING, ROUTINE]);

    let (result, sessions) = stopped(&pool, bot(BOT), RunsToStop::Unattended, None).await;
    result.unwrap();
    assert_eq!(sessions, [ROUTINE]);

    // One that cannot be reached is reported, after the others were stopped.
    let (result, sessions) = stopped(&pool, bot(BOT), RunsToStop::All, Some(CHATTING)).await;
    assert!(result.is_err());
    assert_eq!(sessions, [ROUTINE]);

    // Agents on other runtimes are not personal bots.
    let (result, sessions) = stopped(&pool, bot(TEAM_LIKE_BOT), RunsToStop::All, None).await;
    result.unwrap();
    assert!(sessions.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_deleted_bots_chats_are_archived_for_good(pool: PgPool) {
    seed(&pool).await;
    let runs = BotSessionRuns::new(pool.clone(), Arc::new(RecordedActions::default()));
    let sessions = PgAgentSessionRepo::new(
        pool.clone(),
        entity_registry_db_utils::OwnedEntityRegistrar::new(
            entity_registry_core::OwnerGrantPolicy::new(
                bots_outbound::pg_bots_repo::PgBotsRepo::new(pool.clone()),
            ),
        ),
    );
    let chat = AgentSessionId::new_from_uuid(IDLE);

    // While the bot lives, its owner archives and restores as they like.
    sessions.set_archived(chat, true).await.unwrap();
    sessions.set_archived(chat, false).await.unwrap();

    sqlx::query!(
        "UPDATE bots SET deleted_at = now() WHERE id = $1",
        bot(BOT).as_uuid()
    )
    .execute(&pool)
    .await
    .unwrap();
    for _ in 0..2 {
        runs.close_chats(&owner(), bot(BOT)).await.unwrap();
    }
    for id in [CHATTING, ROUTINE, IDLE] {
        let id = AgentSessionId::new_from_uuid(id);
        assert!(sessions.get(id).await.unwrap().is_archived());
        let restored = sessions.set_archived(id, false).await;
        assert!(matches!(restored, Err(AgentSessionError::Archived(refused)) if refused == id));
    }
    let other = AgentSessionId::new_from_uuid(OTHER_BOTS);
    assert!(!sessions.get(other).await.unwrap().is_archived());
}
