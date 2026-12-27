use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;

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
