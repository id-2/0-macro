use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::super::readers::PgReaders;
use super::super::routine_run_notifications::test::CapturingIngress;
use super::*;

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn everyone_listed_is_told_once_in_their_language(pool: PgPool) {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
            ('00000000-0000-0000-0000-000000000001', 'a', 'a@example.com', 'a'),
            ('00000000-0000-0000-0000-000000000002', 'b', 'b@example.com', 'b');
        INSERT INTO "User" (id, email, rox_user_id, language) VALUES
            ('macro|a@example.com', 'a@example.com', '00000000-0000-0000-0000-000000000001', NULL),
            ('macro|b@example.com', 'b@example.com', '00000000-0000-0000-0000-000000000002', 'ru');
        INSERT INTO personal_bot_release_notices (user_id, renamed) VALUES
            ('macro|a@example.com', '[]'),
            ('macro|b@example.com', '[{"from": "Mail", "to": "mail-2"}]');
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let ingress = CapturingIngress::default();
    let readers: Arc<dyn Readers> = Arc::new(PgReaders(pool.clone()));

    for _ in 0..2 {
        send_due(&pool, &ingress, &readers).await.unwrap();
    }

    let sent = ingress.0.lock().unwrap();
    let told: Vec<_> = sent
        .iter()
        .map(|sent| {
            let request = &sent["req"];
            let body = request["notification"]["content"]["body"].as_str().unwrap();
            (request["recipient_ids"][0].as_str().unwrap(), body)
        })
        .collect();
    assert_eq!(told.len(), 2);
    assert_eq!(told[0].0, "macro|a@example.com");
    assert!(
        told[0]
            .1
            .starts_with("Your private agents are now personal bots.")
    );
    assert!(!told[0].1.contains('@'), "no tag of theirs changed");
    assert!(told[1].1.starts_with("Ваши личные агенты стали"));
    assert!(
        told[1].1.ends_with("@Mail теперь @mail-2."),
        "{}",
        told[1].1
    );
}
