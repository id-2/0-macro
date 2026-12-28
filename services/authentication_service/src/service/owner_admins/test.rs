use super::*;
use rox_user_id::handle::MailboxHandle;
use sqlx::PgPool;

pub(super) async fn account(conn: &mut PgConnection, email: &str, confirmed: bool) -> Uuid {
    let account = Uuid::now_v7();
    let subject = Uuid::now_v7();
    let profile = format!("macro|{email}");
    sqlx::query("INSERT INTO accounts(id,status) VALUES ($1,'active')")
        .bind(account)
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO rox_user(id,username,email,stripe_customer_id,signup_confirmed)
         VALUES ($1,$2,$2,$3,$4)",
    )
    .bind(subject)
    .bind(email)
    .bind(subject.to_string())
    .bind(confirmed)
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query(r#"INSERT INTO "User"(id,email,rox_user_id) VALUES ($1,$2,$3)"#)
        .bind(&profile)
        .bind(email)
        .bind(subject)
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO account_user_links(account_id,user_profile_id,rox_user_id,is_primary)
         VALUES ($1,$2,$3,true)",
    )
    .bind(account)
    .bind(&profile)
    .bind(subject)
    .execute(&mut *conn)
    .await
    .unwrap();
    account
}

pub(super) async fn set_agent(conn: &mut PgConnection, email: &str, is_agent: bool) {
    sqlx::query(r#"UPDATE "User" SET "isAgent" = $2 WHERE email = $1"#)
        .bind(email)
        .bind(is_agent)
        .execute(conn)
        .await
        .unwrap();
}

fn grant(email: &str, role: &str) -> Value {
    json!({"action": "grant_admin", "email": email, "role": role})
}

async fn apply(conn: &mut PgConnection, input: &Value) -> Result<Value, ChangeError> {
    let (_, prepared) = prepare(conn, input).await?;
    prepared.apply(conn, Uuid::now_v7(), Uuid::now_v7()).await
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn a_grant_is_linked_to_the_account_the_address_belongs_to(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let holder = account(&mut tx, "holder@example.org", true).await;
    let login = account(&mut tx, "ada.example@rox.one", true).await;
    account(&mut tx, "pending@example.org", false).await;

    let by_login = apply(&mut tx, &grant("ada.example@rox.one", "admin"))
        .await
        .unwrap();
    assert_eq!(by_login["account_id"], json!(login));

    let handle = MailboxHandle::parse("ada.example").unwrap();
    rox_db_client::user::handles::claim_handle_for_account_in_tx(&mut tx, holder, &handle, None)
        .await
        .unwrap();
    // The grant is in use: a later claim of the address doesn't move it.
    let again = apply(&mut tx, &grant("ada.example@rox.one", "admin"))
        .await
        .unwrap();
    assert_eq!(again["account_id"], json!(login));

    let revoke = json!({"action": "revoke_admin", "email": "ada.example@rox.one"});
    apply(&mut tx, &revoke).await.unwrap();
    let (change, _) = prepare(&mut tx, &grant("ada.example@rox.one", "admin"))
        .await
        .unwrap();
    assert_eq!(change.after["account_id"], json!(holder));

    let pending = apply(&mut tx, &grant("pending@example.org", "admin"))
        .await
        .unwrap();
    assert_eq!(pending["account_id"], Value::Null);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn an_owner_leaves_only_when_another_owner_can_sign_in(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let demote = grant(DEFAULT_BOOTSTRAP_OWNER_EMAIL, "admin");
    let revoke = json!({"action": "revoke_admin", "email": DEFAULT_BOOTSTRAP_OWNER_EMAIL});
    // Granted before anyone signed up with it: it can't stand in for the owner.
    apply(&mut tx, &grant("ada@example.org", "owner"))
        .await
        .unwrap();
    for input in [&demote, &revoke] {
        assert!(matches!(
            apply(&mut tx, input).await,
            Err(ChangeError::LastOwner)
        ));
    }

    // An agent's profile is never admitted, so it can't stand in either.
    account(&mut tx, "ada@example.org", true).await;
    set_agent(&mut tx, "ada@example.org", true).await;
    assert!(matches!(
        apply(&mut tx, &demote).await,
        Err(ChangeError::LastOwner)
    ));

    set_agent(&mut tx, "ada@example.org", false).await;
    apply(&mut tx, &demote).await.unwrap();
    assert!(matches!(
        apply(&mut tx, &grant("ada@example.org", "admin")).await,
        Err(ChangeError::LastOwner)
    ));
}
