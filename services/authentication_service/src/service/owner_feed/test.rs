use rox_db_migrator::ROX_DB_MIGRATIONS;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{prepare, read};
use crate::service::owner_change::ChangeError;

/// Prepares twice, as the preview and the signed command do, and applies.
async fn change(conn: &mut PgConnection, input: Value) -> Result<Value, ChangeError> {
    let (preview, _) = prepare(conn, &input).await?;
    let (signed, action) = prepare(conn, &input).await?;
    assert_eq!(json!(preview), json!(signed), "the preview must hold");
    action.apply(conn, Uuid::now_v7(), Uuid::now_v7()).await
}

async fn source(conn: &mut PgConnection, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    change(
        conn,
        json!({"action": "save_source", "source_id": id, "name": name, "role": "rox",
               "description": "Ours", "active": true}),
    )
    .await
    .expect("source");
    id
}

fn save(item: Uuid, source: Uuid, revision: Option<i32>, title: &str) -> Value {
    json!({"action": "save_item", "item_id": item, "expected_revision": revision,
           "source_id": source, "category_slug": "ai", "title": title, "summary": "Text",
           "url": "https://example.com/a"})
}

fn status(item: Uuid, revision: i32, status: &str) -> Value {
    json!({"action": "set_status", "item_id": item, "expected_revision": revision,
           "status": status})
}

async fn item(conn: &mut PgConnection, id: Uuid) -> Value {
    read(conn, json!({"view": "item", "item_id": id}))
        .await
        .expect("item")
}

async fn community_post(conn: &mut PgConnection, source_type: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO feed_items (id, source_type, source_name, domain, category_group,
                                 category_slug, title, summary, author_id, author_name)
         VALUES ($1, $2, 'Ada', 'rox.one', 'topic', 'ai', 'Hello', 'Mine', $1, 'Ada')",
    )
    .bind(id)
    .bind(source_type)
    .execute(conn)
    .await
    .expect("post");
    id
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_post_goes_from_draft_to_archive_and_back(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let source = source(conn, "Rox").await;
    let id = Uuid::now_v7();
    change(conn, save(id, source, None, "First"))
        .await
        .expect("create");
    let draft = item(conn, id).await;
    assert_eq!(draft["item"]["status"], "draft");
    assert_eq!(draft["item"]["published_at"], Value::Null);
    assert_eq!(draft["item"]["revision"], 1);

    // The same id cannot be created twice, and an edit names what it saw.
    for stale in [save(id, source, None, "x"), save(id, source, Some(7), "x")] {
        assert!(matches!(
            change(conn, stale).await,
            Err(ChangeError::Conflict)
        ));
    }
    change(conn, save(id, source, Some(1), "Second"))
        .await
        .expect("edit");
    change(conn, status(id, 2, "published"))
        .await
        .expect("publish");
    let published = item(conn, id).await["item"]["published_at"].clone();
    change(conn, status(id, 3, "archived"))
        .await
        .expect("archive");
    assert!(matches!(
        change(conn, status(id, 4, "published")).await,
        Err(ChangeError::Conflict)
    ));
    change(conn, status(id, 4, "unpublished"))
        .await
        .expect("unarchive");
    change(conn, status(id, 5, "published"))
        .await
        .expect("publish again");

    change(
        conn,
        json!({"action": "restore_revision", "item_id": id, "expected_revision": 6, "revision": 1}),
    )
    .await
    .expect("restore");
    let restored = item(conn, id).await;
    assert_eq!(restored["item"]["title"], "First");
    // The text comes back, not the state it had then.
    assert_eq!(restored["item"]["status"], "published");
    assert_eq!(restored["item"]["published_at"], published);
    let actions: Vec<&str> = restored["history"]
        .as_array()
        .expect("history")
        .iter()
        .map(|entry| entry["action"].as_str().expect("action"))
        .collect();
    assert_eq!(
        actions,
        [
            "restore",
            "publish",
            "unarchive",
            "archive",
            "publish",
            "edit",
            "create"
        ]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_audit_record_holds_no_text(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let source = source(conn, "Rox").await;
    let id = Uuid::now_v7();
    change(conn, save(id, source, None, "Private plan"))
        .await
        .expect("create");
    let (record, _) = prepare(conn, &save(id, source, Some(1), "Secret plan"))
        .await
        .expect("edit");
    let kept = json!(record).to_string();
    assert!(
        !kept.contains("plan") && !kept.contains("example.com"),
        "{kept}"
    );
    assert_eq!(record.after["changed"], json!(["title"]));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn community_posts_are_moderated_but_not_rewritten(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let source = source(conn, "Rox").await;
    let id = community_post(conn, "user").await;
    assert!(matches!(
        change(conn, save(id, source, Some(1), "Changed")).await,
        Err(ChangeError::Forbidden)
    ));
    change(conn, status(id, 1, "unpublished"))
        .await
        .expect("withdraw");
    change(
        conn,
        json!({"action": "set_placement", "item_id": id, "expected_revision": 2,
               "show_in_all": false, "show_in_own": true, "rank": 3}),
    )
    .await
    .expect("place");
    let seen = item(conn, id).await;
    assert_eq!(seen["item"]["feed"], "community");
    assert_eq!(seen["item"]["title"], "Hello");
    assert_eq!(seen["item"]["author_name"], "Ada");
    assert_eq!(seen["item"]["rank"], 3);
    // The state before the first change is kept, without the person's text.
    let history = seen["history"].as_array().expect("history");
    assert_eq!(history.len(), 3);
    assert_eq!(history[2]["action"], "baseline");
    assert!(
        history
            .iter()
            .all(|entry| entry["snapshot"]["title"].is_null())
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn closed_circles_stay_closed_to_the_owner(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let org = community_post(conn, "org").await;
    let open = community_post(conn, "user").await;
    for (item, visibility) in [
        (org, "public"),
        (open, "private_named"),
        (open, "private_anon"),
        (open, "public"),
    ] {
        sqlx::query(
            "INSERT INTO feed_comments (id, item_id, author_id, author_name, body, visibility)
             VALUES ($1, $2, $1, 'Bob', $3, $3)",
        )
        .bind(Uuid::now_v7())
        .bind(item)
        .bind(visibility)
        .execute(&mut *conn)
        .await
        .expect("comment");
    }
    let items = read(conn, json!({"view": "items"})).await.expect("items");
    assert_eq!(items["items"].as_array().expect("items").len(), 1);
    for closed in [
        read(conn, json!({"view": "item", "item_id": org})).await,
        change(conn, status(org, 1, "unpublished")).await,
        change(conn, json!({"action": "reset_counters", "item_id": org})).await,
    ] {
        assert!(matches!(closed, Err(ChangeError::Missing)));
    }
    let comments = read(conn, json!({"view": "comments"}))
        .await
        .expect("comments");
    let comments = comments["comments"].as_array().expect("comments");
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0]["body"], "public");

    let hide =
        json!({"action": "set_comment_hidden", "comment_id": comments[0]["id"], "hidden": true});
    change(conn, hide.clone()).await.expect("hide");
    assert!(matches!(
        change(conn, hide).await,
        Err(ChangeError::Conflict)
    ));
    let hidden = read(conn, json!({"view": "comments", "hidden": true}))
        .await
        .expect("hidden");
    assert_eq!(hidden["comments"].as_array().expect("comments").len(), 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn resetting_counters_clears_the_records_behind_them(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let (one, other) = (
        community_post(conn, "user").await,
        community_post(conn, "user").await,
    );
    for id in [one, other] {
        for statement in [
            "UPDATE feed_items SET views_count = 9, upvotes = 2, downvotes = 1 WHERE id = $1",
            "INSERT INTO feed_votes (item_id, user_id, direction) VALUES ($1, $1, 1)",
            "INSERT INTO feed_views (item_id, user_id) VALUES ($1, $1)",
            "INSERT INTO feed_reactions (item_id, user_id, emoji) VALUES ($1, $1, '🔥')",
            "INSERT INTO feed_bookmarks (item_id, user_id) VALUES ($1, $1)",
        ] {
            sqlx::query(statement)
                .bind(id)
                .execute(&mut *conn)
                .await
                .expect("counter");
        }
    }
    let cleared = json!({"posts": 1, "views": 9, "votes": 3, "reactions": 1});
    assert_eq!(
        change(conn, json!({"action": "reset_counters", "item_id": one}))
            .await
            .expect("one"),
        cleared
    );
    // The other post kept its numbers until everything is reset.
    assert_eq!(item(conn, other).await["item"]["views_count"], 9);
    assert_eq!(
        change(conn, json!({"action": "reset_counters"}))
            .await
            .expect("all"),
        cleared
    );
    for (table, left) in [
        ("feed_votes", 0),
        ("feed_views", 0),
        ("feed_reactions", 0),
        ("feed_bookmarks", 2),
        ("feed_items", 2),
    ] {
        let count: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(&mut *conn)
            .await
            .expect("count");
        assert_eq!(count, left, "{table}");
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn sources_and_categories_are_edited_and_retired(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let first = source(conn, "Rox").await;
    let twin = json!({"action": "save_source", "source_id": Uuid::now_v7(), "name": "ROX",
                      "role": "external", "active": true});
    assert!(matches!(
        change(conn, twin).await,
        Err(ChangeError::Conflict)
    ));
    let category = |slug: &str, revision: Option<i32>, label: Option<&str>, active: bool| {
        json!({"action": "save_category", "slug": slug, "expected_revision": revision,
               "group": "topic", "label_ru": label, "active": active, "position": 1})
    };
    // A category the app cannot translate itself needs a name.
    assert!(matches!(
        change(conn, category("robots", None, None, true)).await,
        Err(ChangeError::Invalid)
    ));
    change(conn, category("robots", None, Some("Роботы"), true))
        .await
        .expect("new category");
    change(conn, category("ai", Some(1), None, false))
        .await
        .expect("retire");
    assert!(matches!(
        change(conn, save(Uuid::now_v7(), first, None, "x")).await,
        Err(ChangeError::Conflict)
    ));
    let listed = read(conn, json!({"view": "categories"}))
        .await
        .expect("categories");
    assert_eq!(listed["categories"].as_array().expect("array").len(), 41);
    let sources = read(conn, json!({"view": "sources"}))
        .await
        .expect("sources");
    assert_eq!(sources["sources"][0]["name"], "Rox");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_list_is_searched_filtered_and_paged(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let source = source(conn, "Rox").await;
    for title in ["Новый поиск", "100% готово", "Третья"] {
        change(conn, save(Uuid::now_v7(), source, None, title))
            .await
            .expect("create");
    }
    community_post(conn, "user").await;
    for (filter, count) in [
        (json!({"search": "НОВЫЙ"}), 1),
        // A percent sign is text, not a pattern.
        (json!({"search": "%"}), 1),
        (json!({"status": "draft"}), 3),
        (json!({"feed": "community"}), 1),
        (json!({"source_id": source}), 3),
        (json!({"category_slug": "food"}), 0),
    ] {
        let mut query = filter.clone();
        query["view"] = json!("items");
        let found = read(conn, query).await.expect("list");
        assert_eq!(
            found["items"].as_array().expect("items").len(),
            count,
            "{filter}"
        );
    }
    let mut seen = Vec::new();
    let mut after = Value::Null;
    loop {
        let page = read(conn, json!({"view": "items", "limit": 3, "after": after}))
            .await
            .expect("page");
        let items = page["items"].as_array().expect("items");
        seen.extend(items.iter().map(|item| item["id"].to_string()));
        if page["more"] == json!(false) {
            break;
        }
        after = items.last().expect("last")["id"].clone();
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 4);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn malformed_commands_are_refused(pool: PgPool) {
    let conn = &mut *pool.acquire().await.expect("conn");
    let source = source(conn, "Rox").await;
    let with = |field: &str, value: Value| {
        let mut input = save(Uuid::now_v7(), source, None, "Title");
        input[field] = value;
        input
    };
    for input in [
        with("url", json!("javascript:alert(1)")),
        with("media_url", json!("data:text/html,x")),
        with("title", json!("  ")),
        with("item_id", json!(Uuid::nil())),
        with("extra", json!(1)),
        json!({"action": "delete_item"}),
        json!({"action": "save_source", "source_id": Uuid::now_v7(), "name": "x", "role": "boss", "active": true}),
        json!({"action": "save_category", "slug": "Bad Slug", "group": "topic", "label_ru": "x", "active": true, "position": 0}),
    ] {
        assert!(
            matches!(change(conn, input.clone()).await, Err(ChangeError::Invalid)),
            "{input}"
        );
    }
}
