use super::*;
use async_graphql::{EmptySubscription, Schema};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;

struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn rox_feed_items(
        &self,
        ctx: &Context<'_>,
        source_type: Option<String>,
        category_slug: Option<String>,
        limit: Option<i32>,
        filter: Option<FeedItemsFilter>,
    ) -> async_graphql::Result<Vec<GraphqlFeedItem>> {
        list_feed_items(ctx, source_type, category_slug, limit, filter).await
    }

    async fn rox_feed_categories(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<GraphqlFeedCategory>> {
        list_feed_categories(ctx).await
    }

    async fn rox_feed_comments(
        &self,
        ctx: &Context<'_>,
        item_id: ID,
    ) -> async_graphql::Result<Vec<GraphqlFeedComment>> {
        list_feed_comments(ctx, item_id).await
    }
}

#[tokio::test]
async fn private_anon_strips_identity_even_over_graphql() {
    let svc_impl = Arc::new(InMemoryRoxFeedService::default());
    let svc: Arc<dyn RoxFeedApi> = svc_impl.clone();

    let author_schema = Schema::build(QueryRoot, RoxFeedMutationRoot, EmptySubscription)
        .data(svc.clone())
        .data(RoxUserIdStr::try_from_email("alice@example.com").unwrap())
        .finish();

    let created = author_schema
        .execute(
            r#"mutation { createFeedPost(input: { sourceType: "user", sourceName: "Rox", categoryGroup: "topic", categorySlug: "ai", title: "Release", summary: "Details", authorName: "Alice" }) { id } }"#,
        )
        .await;
    assert!(created.errors.is_empty(), "{:?}", created.errors);
    let item_id = created.data.into_json().expect("json")["createFeedPost"]["id"]
        .as_str()
        .expect("id")
        .to_owned();

    let voted = author_schema
        .execute(format!(
            r#"mutation {{ voteFeedItem(input: {{ itemId: "{item_id}", direction: 1 }}) {{ score }} }}"#
        ))
        .await;
    assert!(voted.errors.is_empty(), "{:?}", voted.errors);
    assert_eq!(
        voted.data.into_json().expect("json")["voteFeedItem"]["score"],
        1
    );

    let anon = author_schema
        .execute(format!(
            r#"mutation {{ addFeedComment(input: {{ itemId: "{item_id}", authorName: "Alice", body: "Secret", visibility: "private_anon" }}) {{ id authorId authorName visibility }} }}"#
        ))
        .await;
    assert!(anon.errors.is_empty(), "{:?}", anon.errors);
    let anon_json = anon.data.into_json().expect("json");
    assert!(anon_json["addFeedComment"]["authorId"].is_null());
    assert!(anon_json["addFeedComment"]["authorName"].is_null());

    let other_schema = Schema::build(QueryRoot, RoxFeedMutationRoot, EmptySubscription)
        .data(svc.clone())
        .data(RoxUserIdStr::try_from_email("bob@example.com").unwrap())
        .finish();
    let other_named = other_schema
        .execute(format!(
            r#"mutation {{ addFeedComment(input: {{ itemId: "{item_id}", authorName: "Bob", body: "Named private", visibility: "private_named" }}) {{ id authorName visibility }} }}"#
        ))
        .await;
    assert!(other_named.errors.is_empty(), "{:?}", other_named.errors);
    let other_anon = other_schema
        .execute(format!(
            r#"mutation {{ addFeedComment(input: {{ itemId: "{item_id}", authorName: "Bob", body: "Anon private", visibility: "private_anon" }}) {{ id authorId authorName visibility }} }}"#
        ))
        .await;
    assert!(other_anon.errors.is_empty(), "{:?}", other_anon.errors);

    let author_comments = author_schema
        .execute(format!(
            r#"query {{ roxFeedComments(itemId: "{item_id}") {{ body authorId authorName visibility }} }}"#
        ))
        .await;
    assert!(author_comments.errors.is_empty());
    let author_list = author_comments.data.into_json().expect("json")["roxFeedComments"]
        .as_array()
        .expect("array")
        .clone();
    assert_eq!(author_list.len(), 3);
    let bob_named = author_list
        .iter()
        .find(|c| c["body"] == "Named private")
        .expect("named comment");
    assert_eq!(bob_named["authorName"], "bob");
    let bob_anon = author_list
        .iter()
        .find(|c| c["body"] == "Anon private")
        .expect("anon comment");
    assert!(bob_anon["authorId"].is_null());
    assert!(bob_anon["authorName"].is_null());

    let third_schema = Schema::build(QueryRoot, RoxFeedMutationRoot, EmptySubscription)
        .data(svc)
        .data(RoxUserIdStr::try_from_email("carol@example.com").unwrap())
        .finish();
    let third_comments = third_schema
        .execute(format!(
            r#"query {{ roxFeedComments(itemId: "{item_id}") {{ id body }} }}"#
        ))
        .await;
    assert!(third_comments.errors.is_empty());
    assert_eq!(
        third_comments.data.into_json().expect("json")["roxFeedComments"]
            .as_array()
            .expect("array")
            .len(),
        0
    );
}

type FeedSchema = Schema<QueryRoot, RoxFeedMutationRoot, EmptySubscription>;

fn schema(svc: &Arc<dyn RoxFeedApi>, viewer: Option<&str>) -> FeedSchema {
    let builder =
        Schema::build(QueryRoot, RoxFeedMutationRoot, EmptySubscription).data(svc.clone());
    match viewer {
        Some(email) => builder.data(RoxUserIdStr::try_from_email(email).unwrap()),
        None => builder,
    }
    .finish()
}

fn create(source_type: &str, links: &str) -> String {
    format!(
        r#"mutation {{ createFeedPost(input: {{ sourceType: "{source_type}", sourceName: "S", categoryGroup: "topic", categorySlug: "ai", title: "Release", summary: "Details", authorName: "A" {links} }}) {{ id domain url }} }}"#
    )
}

async fn run(schema: &FeedSchema, operation: &str) -> Result<serde_json::Value, String> {
    let response = schema.execute(operation).await;
    match response.errors.first() {
        None => Ok(response.data.into_json().expect("json")),
        Some(error) => Err(error
            .extensions
            .as_ref()
            .and_then(|ext| ext.get("code"))
            .map(|code| code.to_string().replace('"', ""))
            .unwrap_or_default()),
    }
}

/// Every operation that names a post.
fn item_operations(id: &str) -> [String; 6] {
    [
        format!(r#"mutation {{ recordFeedView(itemId: "{id}") }}"#),
        format!(r#"mutation {{ toggleFeedReaction(itemId: "{id}", emoji: "🔥") {{ id }} }}"#),
        format!(r#"query {{ roxFeedComments(itemId: "{id}") {{ id }} }}"#),
        format!(
            r#"mutation {{ voteFeedItem(input: {{ itemId: "{id}", direction: 1 }}) {{ title }} }}"#
        ),
        format!(r#"mutation {{ toggleFeedBookmark(itemId: "{id}") }}"#),
        format!(
            r#"mutation {{ addFeedComment(input: {{ itemId: "{id}", authorName: "B", body: "Hi", visibility: "public" }}) {{ id }} }}"#
        ),
    ]
}

async fn org_posts_stay_with_their_author(svc: Arc<dyn RoxFeedApi>) {
    const LIST: &str = "query { roxFeedItems { id } }";
    let author = schema(&svc, Some("alice@example.com"));
    let stranger = schema(&svc, Some("bob@example.com"));

    let org = run(&author, &create("org", "")).await.expect("org post");
    let org_id = org["createFeedPost"]["id"].as_str().expect("id").to_owned();
    let user = run(&author, &create("user", "")).await.expect("user post");
    let user_id = user["createFeedPost"]["id"]
        .as_str()
        .expect("id")
        .to_owned();

    let seen = run(&stranger, LIST).await.expect("list");
    assert_eq!(seen["roxFeedItems"], serde_json::json!([{ "id": user_id }]));
    let own = run(&author, LIST).await.expect("list");
    assert_eq!(own["roxFeedItems"].as_array().expect("array").len(), 2);

    for operation in item_operations(&org_id) {
        assert_eq!(
            run(&stranger, &operation).await,
            Err("NOT_FOUND".to_owned())
        );
        run(&author, &operation).await.expect("the author may");
    }
    for operation in item_operations(&user_id) {
        run(&stranger, &operation)
            .await
            .expect("a user post is open");
    }
}

#[tokio::test]
async fn org_posts_stay_with_their_author_in_memory() {
    org_posts_stay_with_their_author(Arc::new(InMemoryRoxFeedService::default())).await;
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn org_posts_stay_with_their_author_in_postgres(pool: PgPool) {
    org_posts_stay_with_their_author(Arc::new(PgRoxFeedService::new(pool))).await;
}

#[tokio::test]
async fn signed_out_callers_read_nothing() {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(InMemoryRoxFeedService::default());
    let anonymous = schema(&svc, None);
    let listed = run(&anonymous, "query { roxFeedItems { id } }").await;
    assert_eq!(listed, Err("UNAUTHENTICATED".to_owned()));
}

#[tokio::test]
async fn posts_with_a_reserved_source_or_a_bad_link_are_refused() {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(InMemoryRoxFeedService::default());
    let viewer = schema(&svc, Some("alice@example.com"));
    for operation in [
        create("curated", ""),
        create("user", r#", url: "javascript:alert(1)""#),
        create("user", r#", mediaUrl: "data:text/html,x""#),
    ] {
        assert_eq!(run(&viewer, &operation).await, Err("INVALID".to_owned()));
    }
    let post = run(
        &viewer,
        &create("user", r#", url: "https://user@example.com:8443/a""#),
    )
    .await
    .expect("web link");
    assert_eq!(post["createFeedPost"]["domain"], "example.com");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn database_errors_are_not_shown(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    pool.close().await;
    let response = schema(&svc, Some("alice@example.com"))
        .execute("query { roxFeedItems { id } }")
        .await;
    assert_eq!(response.errors[0].message, "feed storage failed");
}

/// A post and comments are signed with the caller's profile name, whatever name
/// the request carries. Without a profile name the mailbox part stands in, as
/// it does for channel senders.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn posts_and_comments_are_signed_with_the_profile_name(pool: PgPool) {
    for statement in [
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES
            ('b1111111-1111-1111-1111-111111111111', 'full@example.com', 'full@example.com', 'cus_full'),
            ('b2222222-2222-2222-2222-222222222222', 'first@example.com', 'first@example.com', 'cus_first'),
            ('b3333333-3333-3333-3333-333333333333', 'unset@example.com', 'unset@example.com', 'cus_unset')"#,
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES
            ('macro|full@example.com', 'full@example.com', 'b1111111-1111-1111-1111-111111111111'),
            ('macro|first@example.com', 'first@example.com', 'b2222222-2222-2222-2222-222222222222'),
            ('macro|unset@example.com', 'unset@example.com', 'b3333333-3333-3333-3333-333333333333')"#,
        r#"INSERT INTO rox_user_info (rox_user_id, first_name, last_name) VALUES
            ('b1111111-1111-1111-1111-111111111111', 'Ada', 'Lovelace'),
            ('b2222222-2222-2222-2222-222222222222', 'Grace', 'N/A'),
            ('b3333333-3333-3333-3333-333333333333', 'N/A', ' ')"#,
    ] {
        sqlx::query(statement).execute(&pool).await.expect("person");
    }
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool));

    for (email, name) in [
        ("full@example.com", "Ada Lovelace"),
        ("first@example.com", "Grace"),
        ("unset@example.com", "unset"),
        ("missing@example.com", "missing"),
    ] {
        let viewer = schema(&svc, Some(email));
        let post = run(
            &viewer,
            r#"mutation { createFeedPost(input: { sourceType: "user", sourceName: "Rox", categoryGroup: "topic", categorySlug: "ai", title: "Release", summary: "Details", authorName: "Rox" }) { id sourceName authorName } }"#,
        )
        .await
        .expect("post");
        let post = &post["createFeedPost"];
        assert_eq!(post["authorName"], name);
        assert_eq!(post["sourceName"], name);

        let id = post["id"].as_str().expect("id");
        for visibility in ["public", "private_named"] {
            run(
                &viewer,
                &format!(
                    r#"mutation {{ addFeedComment(input: {{ itemId: "{id}", authorName: "Rox", body: "Hi", visibility: "{visibility}" }}) {{ id }} }}"#
                ),
            )
            .await
            .expect("comment");
        }
        let read = run(
            &viewer,
            &format!(r#"query {{ roxFeedComments(itemId: "{id}") {{ authorName }} }}"#),
        )
        .await
        .expect("comments");
        assert_eq!(
            read["roxFeedComments"],
            serde_json::json!([{ "authorName": name }, { "authorName": name }])
        );
    }
}

/// Adds a post of Rox's editors directly, as the owner's screen would.
async fn add_curated(pool: &PgPool, title: &str, columns: &str, values: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(&format!(
        "INSERT INTO feed_items (id, source_type, source_name, domain, category_group,
                                 category_slug, title, summary, author_name{columns})
         VALUES ($1, 'curated', 'Old name', 'example.com', 'topic', 'ai', $2, '', 'Rox'{values})"
    ))
    .bind(id)
    .bind(title)
    .execute(pool)
    .await
    .expect("curated post");
    id
}

async fn titles(schema: &FeedSchema, filter: &str) -> Vec<String> {
    let listed = run(
        schema,
        &format!("query {{ roxFeedItems({filter}) {{ title }} }}"),
    )
    .await
    .expect("list");
    listed["roxFeedItems"]
        .as_array()
        .expect("array")
        .iter()
        .map(|item| item["title"].as_str().expect("title").to_owned())
        .collect()
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn each_feed_shows_published_posts_placed_in_it(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    let viewer = schema(&svc, Some("alice@example.com"));
    for (title, columns, values) in [
        ("everywhere", "", ""),
        ("own only", ", show_in_all", ", false"),
        ("combined only", ", show_in_own", ", false"),
        ("draft", ", status", ", 'draft'"),
        ("withdrawn", ", status", ", 'unpublished'"),
        ("archived", ", status", ", 'archived'"),
    ] {
        add_curated(&pool, title, columns, values).await;
    }
    run(&viewer, &create("user", "")).await.expect("user post");

    for (feed, mut expected) in [
        ("all", vec!["Release", "combined only", "everywhere"]),
        ("rox", vec!["own only", "everywhere"]),
        ("community", vec!["Release"]),
    ] {
        let mut seen = titles(&viewer, &format!(r#"filter: {{ feed: "{feed}" }}"#)).await;
        seen.sort();
        expected.sort_unstable();
        assert_eq!(seen, expected, "{feed}");
    }
    // A client from before the feeds asks for neither.
    assert_eq!(titles(&viewer, "limit: 50").await.len(), 3);
    assert_eq!(
        run(
            &viewer,
            r#"query { roxFeedItems(filter: { feed: "x" }) { id } }"#
        )
        .await,
        Err("INVALID".to_owned())
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn hidden_posts_answer_as_missing(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    let viewer = schema(&svc, Some("alice@example.com"));
    for status in ["'draft'", "'unpublished'", "'archived'"] {
        let id = add_curated(&pool, "x", ", status", &format!(", {status}")).await;
        for operation in item_operations(&id.to_string()) {
            assert_eq!(run(&viewer, &operation).await, Err("NOT_FOUND".to_owned()));
        }
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn pages_follow_rank_then_publication_without_gaps_or_repeats(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    let viewer = schema(&svc, Some("alice@example.com"));
    // Equal publication times: only the id tells the middle three apart.
    for (title, rank, at) in [
        ("pinned", 5, "2026-01-01"),
        ("a", 0, "2026-03-01"),
        ("b", 0, "2026-03-01"),
        ("c", 0, "2026-03-01"),
        ("oldest", 0, "2026-02-01"),
    ] {
        add_curated(
            &pool,
            title,
            ", rank, published_at",
            &format!(", {rank}, '{at}'"),
        )
        .await;
    }
    let mut seen = Vec::new();
    let mut after = String::new();
    loop {
        let page = run(
            &viewer,
            &format!(
                r#"query {{ roxFeedItems(limit: 2, filter: {{ feed: "rox" {after} }}) {{ id title }} }}"#
            ),
        )
        .await
        .expect("page");
        let page = page["roxFeedItems"].as_array().expect("array").clone();
        let Some(last) = page.last() else { break };
        after = format!(r#", after: {}"#, last["id"]);
        seen.extend(
            page.iter()
                .map(|item| item["title"].as_str().expect("title").to_owned()),
        );
    }
    assert_eq!(seen, ["pinned", "c", "b", "a", "oldest"]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_post_carries_its_source_and_what_the_viewer_did(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    let source = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO feed_sources (id, name, role, description) VALUES ($1, 'New name', 'rox', 'Ours')",
    )
    .bind(source)
    .execute(&pool)
    .await
    .expect("source");
    let id = add_curated(
        &pool,
        "x",
        ", editorial_source_id",
        &format!(", '{source}'"),
    )
    .await;
    let alice = schema(&svc, Some("alice@example.com"));
    let bob = schema(&svc, Some("bob@example.com"));
    for operation in item_operations(&id.to_string()) {
        run(&alice, &operation).await.expect("operation");
    }
    // Opening the post again is not another view.
    let again = format!(r#"mutation {{ recordFeedView(itemId: "{id}") }}"#);
    assert_eq!(
        run(&alice, &again).await.expect("view")["recordFeedView"],
        1
    );

    const LIST: &str = "query { roxFeedItems { sourceName sourceRole sourceDescription viewsCount \
        score viewerVote viewerBookmarked commentsCount reactions { emoji count mine } } }";
    let post = |mine: bool| {
        serde_json::json!([{
            "sourceName": "New name", "sourceRole": "rox", "sourceDescription": "Ours",
            "viewsCount": 1, "score": 1, "viewerVote": i32::from(mine),
            "viewerBookmarked": mine, "commentsCount": 1,
            "reactions": [{ "emoji": "🔥", "count": 1, "mine": mine }],
        }])
    };
    assert_eq!(
        run(&alice, LIST).await.expect("list")["roxFeedItems"],
        post(true)
    );
    assert_eq!(
        run(&bob, LIST).await.expect("list")["roxFeedItems"],
        post(false)
    );
    assert_eq!(titles(&alice, "filter: { bookmarked: true }").await, ["x"]);
    assert!(
        titles(&bob, "filter: { bookmarked: true }")
            .await
            .is_empty()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_comment_hidden_by_moderation_is_gone_for_everybody(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    let author = schema(&svc, Some("alice@example.com"));
    let id = add_curated(&pool, "x", "", "").await;
    let [.., comment] = item_operations(&id.to_string());
    run(&author, &comment).await.expect("comment");
    sqlx::query("UPDATE feed_comments SET hidden_at = now()")
        .execute(&pool)
        .await
        .expect("hide");
    let read = run(
        &author,
        &format!(
            r#"query {{ roxFeedComments(itemId: "{id}") {{ id }} roxFeedItems {{ commentsCount }} }}"#
        ),
    )
    .await
    .expect("read");
    assert_eq!(read["roxFeedComments"], serde_json::json!([]));
    assert_eq!(read["roxFeedItems"][0]["commentsCount"], 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn posts_are_filed_under_categories_in_use(pool: PgPool) {
    let svc: Arc<dyn RoxFeedApi> = Arc::new(PgRoxFeedService::new(pool.clone()));
    let viewer = schema(&svc, Some("alice@example.com"));
    const CATEGORIES: &str = "query { roxFeedCategories { slug group labelRu } }";
    let all = run(&viewer, CATEGORIES).await.expect("categories");
    assert_eq!(
        all["roxFeedCategories"].as_array().expect("array").len(),
        40
    );

    run(&viewer, &create("user", "")).await.expect("in use");
    assert_eq!(
        titles(&viewer, r#"filter: { categorySlugs: ["food", "ai"] }"#).await,
        ["Release"]
    );
    assert!(titles(&viewer, r#"categorySlug: "food""#).await.is_empty());
    sqlx::query("UPDATE feed_categories SET active = false WHERE slug = 'ai'")
        .execute(&pool)
        .await
        .expect("retire");
    assert_eq!(
        run(&viewer, &create("user", "")).await,
        Err("INVALID".to_owned())
    );
}
