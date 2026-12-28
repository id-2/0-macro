use super::*;
use crate::extensions_broker_calls::handle_broker_extension;
use crate::extensions_dispatcher::{ToolAccess, handle_extended_broker_call};
use crate::extensions_host_calls::{HostCallBackends, WorkspaceHostCalls};
use extensions::compose::BuiltinCatalog;
use extensions::domain::authority::capability::Scope;
use extensions::domain::authority::ports::CallerRights;
use extensions::outbound::caller_rights_pg::PgCallerRights;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use system_properties_core::model::StatusOption;

const PROFILE: Uuid = Uuid::from_u128(0xc1);
const INSTALL: Uuid = Uuid::from_u128(0xd1);
const MEMBER: &str = "macro|member@example.org";
const ADMIN: &str = "macro|admin@example.org";

async fn team_install(pool: &PgPool) {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
            ('00000000-0000-0000-0000-0000000000b1', 'member@example.org', 'member@example.org', 'cus_member'),
            ('00000000-0000-0000-0000-0000000000b2', 'admin@example.org', 'admin@example.org', 'cus_admin');
        INSERT INTO "User" (id, email, rox_user_id) VALUES
            ('macro|member@example.org', 'member@example.org', '00000000-0000-0000-0000-0000000000b1'),
            ('macro|admin@example.org', 'admin@example.org', '00000000-0000-0000-0000-0000000000b2');
        INSERT INTO team (id, name, owner_id)
            VALUES ('00000000-0000-0000-0000-0000000000a1', 'Team', 'macro|admin@example.org');
        INSERT INTO team_user (user_id, team_id, team_role) VALUES
            ('macro|member@example.org', '00000000-0000-0000-0000-0000000000a1', 'member'),
            ('macro|admin@example.org', '00000000-0000-0000-0000-0000000000a1', 'admin')
            ON CONFLICT DO NOTHING;
        INSERT INTO extension_profiles (id, team_id, name)
            VALUES ('00000000-0000-0000-0000-0000000000c1', '00000000-0000-0000-0000-0000000000a1', 'Team');
        INSERT INTO extension_installs (id, profile_id, package_id, state, enabled, active_version)
            VALUES ('00000000-0000-0000-0000-0000000000d1', '00000000-0000-0000-0000-0000000000c1', 'rox.agent-traces', 'installed', true, '0.1.0');
        "#,
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn save(pool: &PgPool, user: &str, key: &str, value: Value) -> Result<(), RuntimeError> {
    save_install_setting(pool, PROFILE, INSTALL, user, key, &value).await
}

async fn settings(pool: &PgPool) -> Option<Value> {
    sqlx::query_scalar("SELECT settings FROM extension_install_settings WHERE install_id = $1")
        .bind(INSTALL)
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_team_admin_changes_the_teams_settings(pool: PgPool) {
    team_install(&pool).await;
    let endpoint = json!("https://collector.example.org");

    let refused = save(&pool, MEMBER, "otlp-endpoint", endpoint.clone())
        .await
        .unwrap_err();
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(settings(&pool).await, None);

    save(&pool, ADMIN, "otlp-endpoint", endpoint.clone())
        .await
        .unwrap();
    assert_eq!(
        settings(&pool).await,
        Some(json!({ "otlp-endpoint": endpoint }))
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn settings_saved_at_once_all_stay(pool: PgPool) {
    team_install(&pool).await;
    let saves = ["a", "b", "c", "d"].map(|key| save(&pool, ADMIN, key, Value::Null));
    for saved in futures::future::join_all(saves).await {
        saved.unwrap();
    }
    assert_eq!(
        settings(&pool).await,
        Some(json!({ "a": null, "b": null, "c": null, "d": null }))
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn settings_over_the_size_limit_are_refused(pool: PgPool) {
    team_install(&pool).await;
    // Random text, which the column cannot compress under its limit.
    let large: String = (0..3000).map(|_| Uuid::new_v4().to_string()).collect();
    let refused = save(&pool, ADMIN, "note", json!(large)).await.unwrap_err();
    assert_eq!(refused.code, "quota_exceeded");
}

/// Everyone may do everything without the extension, so only the grant decides.
struct AnyRights;

#[async_trait::async_trait]
impl CallerRights for AnyRights {
    async fn holds(
        &self,
        _user: &RoxUserIdStr<'_>,
        _capability: Capability,
        _target: &Target,
    ) -> Result<bool, AuthorityError> {
        Ok(true)
    }
}

/// Records the posts it is asked for; no other call is expected.
#[derive(Default)]
struct Posts(std::sync::Mutex<Vec<(String, Uuid)>>);

#[async_trait::async_trait]
impl WorkspaceHostCalls for Posts {
    async fn read_document(
        &self,
        _user: &RoxUserIdStr<'static>,
        _document_id: &str,
    ) -> Result<Value, RuntimeError> {
        unimplemented!()
    }

    async fn write_document(
        &self,
        _user: &RoxUserIdStr<'static>,
        _document_id: &str,
        _expected_revision: &str,
        _markdown: &str,
    ) -> Result<Value, RuntimeError> {
        unimplemented!()
    }

    async fn set_task_status(
        &self,
        _user: &RoxUserIdStr<'static>,
        _task_id: &str,
        _status: StatusOption,
    ) -> Result<(), RuntimeError> {
        unimplemented!()
    }

    async fn post_message(
        &self,
        user: &RoxUserIdStr<'static>,
        _channel_id: Uuid,
        message_id: Uuid,
        _markdown: String,
    ) -> Result<(), RuntimeError> {
        self.0
            .lock()
            .unwrap()
            .push((user.as_ref().to_owned(), message_id));
        Ok(())
    }
}

fn backends(pool: &PgPool, posts: Arc<Posts>) -> HostCallBackends {
    HostCallBackends {
        workspace: posts,
        platform: Arc::new(Platform::postgres(
            pool.clone(),
            BuiltinCatalog::new(1, Vec::new()),
            Arc::new(AnyRights),
        )),
        recorder: ai_usage_outbound::composition::pg_recorder(pool.clone()),
    }
}

async fn grant(pool: &PgPool, user: &str, capability: &str, scope: Value) {
    sqlx::query(
        "INSERT INTO extension_grants
             (id, install_id, user_id, audience, capability, scope, validity, consent_id,
              granted_for_version, created_at)
         VALUES ($1, $2, $3, 'self', $4, $5, '{\"kind\":\"standing\"}', $6, '0.1.0', now())",
    )
    .bind(Uuid::now_v7())
    .bind(INSTALL)
    .bind(user)
    .bind(capability)
    .bind(scope)
    .bind(Uuid::now_v7())
    .execute(pool)
    .await
    .unwrap();
}

async fn session(pool: &PgPool, id: Uuid, name: &str, age_minutes: i32) {
    sqlx::query(
        "INSERT INTO agent_session
             (id, owner_id, bot_id, model, harness, workspace, name, for_warming, modified_at)
         VALUES ($1, $2, '00000000-0000-0000-0000-00000000b001', 'test', 'in-memory', '', $3, false,
                 now() - make_interval(mins => $4))",
    )
    .bind(id)
    .bind(MEMBER)
    .bind(name)
    .bind(age_minutes)
    .execute(pool)
    .await
    .unwrap();
}

async fn call(
    pool: &PgPool,
    backends: &HostCallBackends,
    user: &str,
    method: &str,
    request: Value,
) -> Result<Value, RuntimeError> {
    handle_extended_broker_call(
        pool,
        backends,
        PROFILE,
        "rox.agent-traces",
        INSTALL,
        user,
        method,
        &[request],
    )
    .await
    .map(Option::unwrap)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn search_returns_only_the_sessions_the_grant_covers(pool: PgPool) {
    team_install(&pool).await;
    sqlx::query(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
         VALUES ('00000000-0000-0000-0000-00000000b001', 'owned', 'Bot', 'bot', true, $1)",
    )
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();
    let (granted, other) = (Uuid::from_u128(0xe1), Uuid::from_u128(0xe2));
    grant(
        &pool,
        MEMBER,
        "sessions.read",
        json!({ "kind": "entities", "object": "agent-session", "ids": [granted.to_string()] }),
    )
    .await;
    let backends = backends(&pool, Arc::default());
    let found = async |pool: &PgPool| {
        call(
            pool,
            &backends,
            MEMBER,
            "sessions.search",
            json!({ "query": "budget" }),
        )
        .await
        .unwrap()["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["sessionId"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };

    // The newest session is the granted one, which once opened the search to all of them.
    session(&pool, granted, "budget draft", 0).await;
    session(&pool, other, "budget secret", 5).await;
    assert_eq!(found(&pool).await, [granted.to_string()]);

    // The newest session is another one, which once refused the whole search.
    sqlx::query("UPDATE agent_session SET modified_at = now() + interval '1 hour' WHERE id = $1")
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(found(&pool).await, [granted.to_string()]);

    // The agent tools read the same sessions, not all that the person can open.
    let access = ToolAccess {
        pool: pool.clone(),
        platform: backends.platform.clone(),
    };
    let read = async |session: Uuid| {
        access
            .require_session(PROFILE, MEMBER, "rox.agent-traces", session)
            .await
            .map_err(|err| err.code)
    };
    assert_eq!(read(granted).await, Ok(()));
    assert_eq!(read(other).await, Err("permission_denied"));

    // A revoked grant over the other session leaves it out, and does not fail the search.
    grant(
        &pool,
        MEMBER,
        "sessions.read",
        json!({ "kind": "entities", "object": "agent-session", "ids": [other.to_string()] }),
    )
    .await;
    sqlx::query(
        "UPDATE extension_grants SET revoked_at = now(), revoked_by = $1
         WHERE scope->'ids' @> to_jsonb($2::text)",
    )
    .bind(MEMBER)
    .bind(other.to_string())
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(read(other).await, Err("permission_revoked"));
    assert_eq!(found(&pool).await, [granted.to_string()]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn two_people_start_a_session_with_the_same_key(pool: PgPool) {
    team_install(&pool).await;
    sqlx::query(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
         VALUES ('00000000-0000-0000-0000-00000000b001', 'owned', 'Bot', 'bot', true, $1)",
    )
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();
    for user in [MEMBER, ADMIN] {
        grant(
            &pool,
            user,
            "sessions.start",
            json!({ "kind": "team", "id": "00000000-0000-0000-0000-0000000000a1" }),
        )
        .await;
    }
    let backends = backends(&pool, Arc::default());
    let start = async |user: &str| {
        let started = handle_broker_extension(
            &pool,
            &backends,
            PROFILE,
            "rox.agent-traces",
            INSTALL,
            user,
            "sessions.start",
            &[json!({
                "agentId": "00000000-0000-0000-0000-00000000b001",
                "idempotencyKey": "daily",
            })],
        )
        .await
        .unwrap()
        .unwrap();
        started["ref"]["id"].as_str().unwrap().to_owned()
    };
    let member = start(MEMBER).await;
    assert_ne!(start(ADMIN).await, member);
    assert_eq!(start(MEMBER).await, member);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn storage_never_shows_project_memory(pool: PgPool) {
    team_install(&pool).await;
    let package = "rox.agent-traces";
    let memory = format!("memory/{}/plan", Uuid::from_u128(0xf1));
    for key in [memory.as_str(), "report"] {
        sqlx::query(
            "INSERT INTO extension_shared_data (profile_id, package_id, key, value)
             VALUES ($1, $2, $3, '{\"content\":\"text\"}')",
        )
        .bind(PROFILE)
        .bind(package)
        .bind(key)
        .execute(&pool)
        .await
        .unwrap();
    }

    let keys = async |prefix: &str| {
        list_storage_keys(&pool, PROFILE, package, MEMBER, prefix, 200)
            .await
            .unwrap()
    };
    assert_eq!(keys("").await, ["report"]);
    assert!(keys("memory/").await.is_empty());
    let get = async |key: &str| {
        fetch_stored_value(&pool, PROFILE, package, MEMBER, key)
            .await
            .unwrap()
    };
    assert_eq!(get(&memory).await, None);
    assert!(get("report").await.is_some());

    // A person's own value under the same prefix is still theirs.
    upsert_user_data(
        &pool,
        PROFILE,
        package,
        MEMBER,
        &memory,
        &json!("mine"),
        None,
    )
    .await
    .unwrap();
    assert_eq!(get(&memory).await, Some((json!("mine"), 1)));
    assert_eq!(keys("memory/").await, [memory.clone()]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn two_people_post_with_the_same_key(pool: PgPool) {
    team_install(&pool).await;
    grant(
        &pool,
        ADMIN,
        "messages.write",
        json!({ "kind": "team", "id": "00000000-0000-0000-0000-0000000000a1" }),
    )
    .await;
    let posts = Arc::new(Posts::default());
    let backends = backends(&pool, posts.clone());
    let post = async |user: &str| {
        let sent = call(
            &pool,
            &backends,
            user,
            "messages.post",
            json!({ "discussionId": Uuid::from_u128(0xc4), "markdown": "Done", "idempotencyKey": "daily" }),
        )
        .await
        .unwrap();
        Uuid::parse_str(sent["messageId"].as_str().unwrap()).unwrap()
    };

    let member = post(MEMBER).await;
    let admin = post(ADMIN).await;
    assert_ne!(member, admin);
    assert_eq!(post(MEMBER).await, member);
    assert_eq!(
        *posts.0.lock().unwrap(),
        [(MEMBER.to_owned(), member), (ADMIN.to_owned(), admin)]
    );
}

/// A catalog release names no real team, and its grant still has to open the person's sessions.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_catalog_grant_opens_the_persons_own_sessions_only(pool: PgPool) {
    team_install(&pool).await;
    sqlx::query(
        "INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
         VALUES ('00000000-0000-0000-0000-00000000b001', 'owned', 'Bot', 'bot', true, $1)",
    )
    .bind(MEMBER)
    .execute(&pool)
    .await
    .unwrap();
    let own = Uuid::from_u128(0xe1);
    session(&pool, own, "own session", 0).await;
    let scope = serde_json::to_value(Scope::INSTALLED_TEAM).unwrap();
    grant(&pool, MEMBER, "sessions.read", scope.clone()).await;
    grant(&pool, ADMIN, "sessions.read", scope).await;
    let access = ToolAccess {
        pool: pool.clone(),
        platform: Arc::new(Platform::postgres(
            pool.clone(),
            BuiltinCatalog::new(1, Vec::new()),
            Arc::new(PgCallerRights::new(pool.clone())),
        )),
    };
    let read = async |user: &str| {
        access
            .require_session(PROFILE, user, "rox.agent-traces", own)
            .await
            .map_err(|err| err.code)
    };

    assert_eq!(read(MEMBER).await, Ok(()));
    assert_eq!(read(ADMIN).await, Err("not_found"));

    sqlx::query("UPDATE extension_profiles SET team_id = NULL, user_id = $1, is_default = true")
        .bind(MEMBER)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(read(MEMBER).await, Ok(()));
}
