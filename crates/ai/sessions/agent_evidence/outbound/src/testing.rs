//! Rows the adapter tests share.

use agent_session_id::AgentSessionId;
use sqlx::PgPool;

const OWNER: &str = "macro|evidence-owner@example.com";

/// A session with the user and bot rows it needs.
pub(crate) async fn seed_session(pool: &PgPool) -> AgentSessionId {
    let email = OWNER.strip_prefix("macro|").unwrap_or(OWNER);
    let rox_user_id = sqlx::query_scalar!(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (username) DO UPDATE SET username = EXCLUDED.username
        RETURNING id
        "#,
        rox_uuid::generate_uuid_v7(),
        email,
        email,
        format!("stripe_{email}"),
    )
    .fetch_one(pool)
    .await
    .expect("insert rox_user");
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3) ON CONFLICT (id) DO NOTHING"#,
        OWNER,
        email,
        rox_user_id,
    )
    .execute(pool)
    .await
    .expect("insert User");
    let bot_id = rox_uuid::generate_uuid_v7();
    sqlx::query!(
        r#"INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id) VALUES ($1, 'owned', 'Evidence Bot', $2, true, $3)"#,
        bot_id,
        format!("evidence-bot-{}", bot_id.simple()),
        OWNER,
    )
    .execute(pool)
    .await
    .expect("insert bot");
    let session = AgentSessionId::new();
    sqlx::query!(
        r#"
        INSERT INTO agent_session (id, owner_id, bot_id, model, harness, repo_url, workspace, name)
        VALUES ($1, $2, $3, 'claude', 'macrod', 'https://github.com/example/example', '/workspace', 'Evidence')
        "#,
        session.as_uuid(),
        OWNER,
        bot_id,
    )
    .execute(pool)
    .await
    .expect("insert agent_session");
    session
}
