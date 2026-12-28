use rox_db_migrator::ROX_DB_MIGRATIONS;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{GlobalDefaults, for_app, prepare, read};
use crate::service::owner_change::ChangeError;

/// Prepares twice, as the preview and the signed command do, and applies.
async fn change(conn: &mut PgConnection, input: Value) -> Result<Value, ChangeError> {
    let (preview, _) = prepare(conn, &input).await?;
    let (signed, action) = prepare(conn, &input).await?;
    assert_eq!(json!(preview), json!(signed), "the preview must hold");
    action.apply(conn, Uuid::now_v7()).await
}

fn publish(revision: i32, slug: &str, title: &str, body: &str) -> Value {
    json!({"action": "publish_skill", "expected_revision": revision, "slug": slug,
           "title": title, "tags": ["Team"], "markdown_body": body})
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_app_gets_what_the_owner_set_and_nothing_before(pool: PgPool) {
    assert_eq!(for_app(&pool).await.unwrap(), GlobalDefaults::default());

    let mut conn = pool.acquire().await.unwrap();
    for input in [
        json!({"action": "save_spaces", "expected_revision": 1, "hidden": ["calls", "mail"]}),
        json!({"action": "save_themes", "expected_revision": 1, "light": "paper",
               "unavailable": ["void"]}),
        json!({"action": "save_models", "expected_revision": 1, "chat": "channel:fast"}),
    ] {
        change(&mut conn, input).await.expect("save");
    }
    assert_eq!(
        for_app(&pool).await.unwrap(),
        GlobalDefaults {
            hidden_spaces: vec!["calls".into(), "mail".into()],
            light_theme: Some("paper".into()),
            dark_theme: None,
            unavailable_themes: vec!["void".into()],
            chat_model: Some("channel:fast".into()),
        }
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_change_needs_a_difference_and_the_current_revision(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    let spaces = |revision: i32, hidden: Value| json!({"action": "save_spaces", "expected_revision": revision, "hidden": hidden});
    for (input, wanted) in [
        // Nothing set and an empty list are the same.
        (spaces(1, json!([])), "Invalid"),
        (spaces(1, json!(["home"])), "Invalid"),
        (spaces(2, json!(["mail"])), "Conflict"),
        (
            json!({"action": "save_themes", "expected_revision": 1, "dark": "void",
                   "unavailable": ["void"]}),
            "Invalid",
        ),
        (
            json!({"action": "save_skills", "expected_revision": 1,
                   "off": [Uuid::now_v7()], "unavailable": []}),
            "Missing",
        ),
    ] {
        let error = prepare(&mut conn, &input).await.err().expect("refused");
        assert_eq!(format!("{error:?}"), wanted, "{input}");
    }
    change(&mut conn, spaces(1, json!(["mail"]))).await.unwrap();
    change(&mut conn, spaces(2, json!([]))).await.unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_owner_gives_everyone_a_skill_and_updates_it(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    let built_in = Uuid::now_v7();
    let revision = Uuid::now_v7();
    sqlx::query("INSERT INTO skills (id, slug, scope_kind, title) VALUES ($1, 'shared-ours', 'system', 'Ours')")
        .bind(built_in)
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO skill_revisions (id, skill_id, revision_number, content_sha256, markdown_body, created_by)
         VALUES ($1, $2, 1, repeat('a', 64), 'x', 'system')",
    )
    .bind(revision)
    .bind(built_in)
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query("UPDATE skills SET latest_revision_id = $1 WHERE id = $2")
        .bind(revision)
        .bind(built_in)
        .execute(&mut *conn)
        .await
        .unwrap();

    let refused = prepare(&mut conn, &publish(1, "ours", "Mine", "body")).await;
    assert!(matches!(refused, Err(ChangeError::Conflict)));

    let first = change(&mut conn, publish(1, "House style", "House style", "v1"))
        .await
        .unwrap();
    let second = change(
        &mut conn,
        publish(2, "shared-house-style", "House style", "v2"),
    )
    .await
    .unwrap();
    assert_eq!(first["skill_id"], second["skill_id"]);

    let page = read(&mut conn, json!({})).await.unwrap();
    let skill = page["skills"]
        .as_array()
        .unwrap()
        .iter()
        .find(|skill| skill["slug"] == "shared-house-style")
        .unwrap();
    assert_eq!(skill["source"], "owner");
    assert_eq!(page["areas"]["skills"]["revision"], 3);

    change(
        &mut conn,
        json!({"action": "save_skills", "expected_revision": 3, "off": [built_in],
               "unavailable": [skill["id"]]}),
    )
    .await
    .unwrap();
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn home_for_everyone_is_set_and_taken_back(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    let widgets = json!([{"id": "tasks", "enabled": true, "span": "1/2"}]);
    change(
        &mut conn,
        json!({"action": "save_home", "expected_revision": 1, "widgets": widgets}),
    )
    .await
    .unwrap();
    let home = |page: Value| page["areas"]["home"]["value"]["widgets"].clone();
    assert_eq!(home(read(&mut conn, json!({})).await.unwrap()), widgets);
    change(
        &mut conn,
        json!({"action": "save_home", "expected_revision": 2}),
    )
    .await
    .unwrap();
    assert_eq!(home(read(&mut conn, json!({})).await.unwrap()), Value::Null);
}
