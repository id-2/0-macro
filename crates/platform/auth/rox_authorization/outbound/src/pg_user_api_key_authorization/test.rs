use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::*;
use rox_authorization_core::ports::UserApiKeyAuthorizationRepo as _;

const API_KEY: &str = "mak_authorization_test_secret";
const USER_EMAIL: &str = "user-api-key-authorization@example.com";
const USER_ID: &str = "macro|user-api-key-authorization@example.com";

async fn insert_user_and_key(pool: &PgPool, user_id: &str, email: &str, key: &str) -> Uuid {
    let rox_user_id = Uuid::new_v4();
    sqlx::query!(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
        VALUES ($1, $2, $2, $3)
        "#,
        rox_user_id,
        email,
        format!("stripe_{rox_user_id}"),
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"
        INSERT INTO "User" (id, email, rox_user_id)
        VALUES ($1, $2, $3)
        "#,
        user_id,
        email,
        rox_user_id,
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"
        INSERT INTO "UserApiKey" (id, name, user_id, hash)
        VALUES ($1, $2, $3, $4)
        "#,
        Uuid::new_v4(),
        "test key",
        user_id,
        &hash_user_api_key(key)[..],
    )
    .execute(pool)
    .await
    .unwrap();
    rox_user_id
}

/// Lets `manager_id` act for [`USER_ID`] with `key`.
async fn insert_manager_grant(pool: &PgPool, manager_id: &str, key: &str) -> Uuid {
    let grant_id = Uuid::now_v7();
    sqlx::query!(
        r#"
        INSERT INTO account_manager_grants
            (id, managed_user_id, manager_user_id, requested_by, status, key_hash)
        VALUES ($1, $2, $3, 'manager', 'active', $4)
        "#,
        grant_id,
        USER_ID,
        manager_id,
        &hash_user_api_key(key)[..],
    )
    .execute(pool)
    .await
    .unwrap();
    grant_id
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn finds_owner_from_user_id_and_rox_user_id(pool: PgPool) {
    let fusion_user_id = insert_user_and_key(&pool, USER_ID, USER_EMAIL, API_KEY).await;
    let repo = PgUserApiKeyAuthorizationRepo::new(pool);

    let owner = repo
        .find_key_owner(API_KEY)
        .await
        .unwrap()
        .expect("valid key");

    assert_eq!(owner.rox_user_id.as_ref(), USER_ID);
    assert_eq!(owner.fusion_user_id, fusion_user_id.to_string());
    assert_eq!(owner.organization_id, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn unknown_key_returns_none(pool: PgPool) {
    insert_user_and_key(&pool, USER_ID, USER_EMAIL, API_KEY).await;
    let repo = PgUserApiKeyAuthorizationRepo::new(pool);

    assert!(repo.find_key_owner("mak_unknown").await.unwrap().is_none());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_manager_credential_resolves_to_the_managed_account_until_revoked(pool: PgPool) {
    const MANAGER_KEY: &str = "mak_manager_secret";
    const MANAGER_ID: &str = "macro|manager-credential@example.com";

    insert_user_and_key(&pool, USER_ID, USER_EMAIL, API_KEY).await;
    insert_user_and_key(
        &pool,
        MANAGER_ID,
        "manager-credential@example.com",
        "mak_own",
    )
    .await;
    let grant_id = insert_manager_grant(&pool, MANAGER_ID, MANAGER_KEY).await;
    let repo = PgUserApiKeyAuthorizationRepo::new(pool.clone());

    let owner = repo.find_key_owner(MANAGER_KEY).await.unwrap().unwrap();
    let credential = owner.account_manager.unwrap();
    assert_eq!(owner.rox_user_id.as_ref(), USER_ID);
    assert_eq!(credential.grant_id, grant_id);
    assert_eq!(credential.manager_user_id.as_ref(), MANAGER_ID);

    let own_key = repo.find_key_owner("mak_own").await.unwrap().unwrap();
    assert_eq!(own_key.rox_user_id.as_ref(), MANAGER_ID);
    assert_eq!(own_key.account_manager, None);

    sqlx::query!(
        "UPDATE account_manager_grants SET status = 'revoked', key_hash = NULL WHERE id = $1",
        grant_id,
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(repo.find_key_owner(MANAGER_KEY).await.unwrap().is_none());
}

const AGENT_ID: &str = "macro|manager-agent@agents.macro.invalid";
const AGENT_MANAGER_KEY: &str = "mak_agent_manager_secret";

/// An agent managing [`USER_ID`]'s account.
async fn agent_managing_the_user(pool: &PgPool) -> PgUserApiKeyAuthorizationRepo {
    insert_user_and_key(pool, USER_ID, USER_EMAIL, API_KEY).await;
    insert_user_and_key(
        pool,
        AGENT_ID,
        "manager-agent@agents.macro.invalid",
        "mak_agent_own",
    )
    .await;
    insert_manager_grant(pool, AGENT_ID, AGENT_MANAGER_KEY).await;
    PgUserApiKeyAuthorizationRepo::new(pool.clone())
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_manager_credential_stops_while_the_person_keeps_a_kind_from_the_agent(pool: PgPool) {
    let repo = agent_managing_the_user(&pool).await;
    assert!(
        repo.find_key_owner(AGENT_MANAGER_KEY)
            .await
            .unwrap()
            .is_some()
    );

    for (level, external_model, works) in [
        ("discover", true, false),
        ("read_content", true, true),
        ("read_content", false, false),
        ("hidden", true, false),
    ] {
        sqlx::query!(
            r#"
            INSERT INTO agent_object_access_defaults
                (agent_user_id, user_id, object_kind, level, external_model)
            VALUES ($1, $2, 'document', $3, $4)
            ON CONFLICT (agent_user_id, user_id, object_kind) DO UPDATE
            SET level = $3, external_model = $4
            "#,
            AGENT_ID,
            USER_ID,
            level,
            external_model,
        )
        .execute(&pool)
        .await
        .unwrap();
        let owner = repo.find_key_owner(AGENT_MANAGER_KEY).await.unwrap();
        assert_eq!(owner.is_some(), works, "{level} {external_model}");
    }

    // The agent's own key and the person's are not the manager credential.
    assert!(
        repo.find_key_owner("mak_agent_own")
            .await
            .unwrap()
            .is_some()
    );
    assert!(repo.find_key_owner(API_KEY).await.unwrap().is_some());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_manager_credential_stops_while_one_object_is_kept_from_the_agent(pool: PgPool) {
    let repo = agent_managing_the_user(&pool).await;
    let grant = |task: Option<Uuid>| {
        sqlx::query!(
            r#"
            INSERT INTO agent_object_access_grants
                (id, agent_user_id, user_id, object_kind, object_id, level, external_model, task_id)
            VALUES ($1, $2, $3, 'email_message', 'message', 'discover', true, $4)
            "#,
            Uuid::now_v7(),
            AGENT_ID,
            USER_ID,
            task,
        )
        .execute(&pool)
    };

    // A grant for one task only adds to the standing level.
    grant(Some(Uuid::now_v7())).await.unwrap();
    assert!(
        repo.find_key_owner(AGENT_MANAGER_KEY)
            .await
            .unwrap()
            .is_some()
    );

    grant(None).await.unwrap();
    assert!(
        repo.find_key_owner(AGENT_MANAGER_KEY)
            .await
            .unwrap()
            .is_none()
    );

    sqlx::query!("UPDATE agent_object_access_grants SET revoked_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        repo.find_key_owner(AGENT_MANAGER_KEY)
            .await
            .unwrap()
            .is_some()
    );
}
