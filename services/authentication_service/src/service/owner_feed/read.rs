//! What the owner's feed screen lists.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::ChangeError;

const HISTORY_LIMIT: i64 = 30;

#[derive(Deserialize)]
#[serde(tag = "view", rename_all = "snake_case", deny_unknown_fields)]
enum FeedRead {
    Items {
        #[serde(default)]
        search: Option<String>,
        #[serde(default)]
        status: Option<String>,
        /// `rox` or `community`.
        #[serde(default)]
        feed: Option<String>,
        #[serde(default)]
        source_id: Option<Uuid>,
        #[serde(default)]
        category_slug: Option<String>,
        /// The last post of the previous page.
        #[serde(default)]
        after: Option<Uuid>,
        #[serde(default)]
        limit: Option<i64>,
    },
    Item {
        item_id: Uuid,
    },
    Sources {},
    Categories {},
    Comments {
        #[serde(default)]
        search: Option<String>,
        #[serde(default)]
        hidden: Option<bool>,
        /// The last comment of the previous page.
        #[serde(default)]
        after: Option<Uuid>,
        #[serde(default)]
        limit: Option<i64>,
    },
}

#[derive(FromRow, Serialize)]
struct ItemRow {
    id: Uuid,
    feed: String,
    source_id: Option<Uuid>,
    source_name: String,
    author_name: String,
    category_slug: String,
    title: String,
    summary: String,
    url: Option<String>,
    media_url: Option<String>,
    status: String,
    show_in_all: bool,
    show_in_own: bool,
    rank: i32,
    revision: i32,
    upvotes: i64,
    downvotes: i64,
    views_count: i64,
    published_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
}

#[derive(FromRow, Serialize)]
struct RevisionRow {
    revision: i32,
    action: String,
    snapshot: Value,
    actor_account_id: Uuid,
    created_at: DateTime<Utc>,
}

#[derive(FromRow, Serialize)]
struct SourceRow {
    id: Uuid,
    name: String,
    role: String,
    description: String,
    url: Option<String>,
    active: bool,
    revision: i32,
    posts: i64,
}

#[derive(FromRow, Serialize)]
struct CategoryRow {
    slug: String,
    group: String,
    label_ru: Option<String>,
    label_en: Option<String>,
    active: bool,
    position: i32,
    revision: i32,
    posts: i64,
}

#[derive(FromRow, Serialize)]
struct CommentRow {
    id: Uuid,
    item_id: Uuid,
    item_title: String,
    author_name: String,
    body: String,
    hidden: bool,
    created_at: DateTime<Utc>,
}

macro_rules! select_items {
    ($($rest:tt)+) => {
        concat!(
            "SELECT i.id, CASE WHEN i.source_type = 'curated' THEN 'rox' ELSE 'community' END AS feed,
                    i.editorial_source_id AS source_id, COALESCE(s.name, i.source_name) AS source_name,
                    i.author_name, i.category_slug, i.title, i.summary, i.url, i.media_url, i.status,
                    i.show_in_all, i.show_in_own, i.rank, i.revision, i.upvotes, i.downvotes,
                    i.views_count, CASE WHEN i.status <> 'draft' THEN i.published_at END AS published_at,
                    i.updated_at
             FROM feed_items i LEFT JOIN feed_sources s ON s.id = i.editorial_source_id
             WHERE i.source_type <> 'org' ",
            $($rest)+
        )
    };
}

fn needle(search: Option<String>) -> Option<String> {
    search
        .map(|search| search.trim().to_lowercase())
        .filter(|search| !search.is_empty())
}

/// Reads one row more than the page to tell whether another follows.
fn page<T>(mut rows: Vec<T>, limit: i64) -> (Vec<T>, bool) {
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    (rows, more)
}

/// Refuses a malformed query before the page itself is read.
pub(crate) fn check(query: &Value) -> Result<(), ChangeError> {
    FeedRead::deserialize(query)
        .map(|_| ())
        .map_err(|_| ChangeError::Invalid)
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    match FeedRead::deserialize(query).map_err(|_| ChangeError::Invalid)? {
        FeedRead::Items {
            search,
            status,
            feed,
            source_id,
            category_slug,
            after,
            limit,
        } => {
            let limit = limit.unwrap_or(50).clamp(1, 100);
            let curated = match feed.as_deref() {
                None => None,
                Some("rox") => Some(true),
                Some("community") => Some(false),
                Some(_) => return Err(ChangeError::Invalid),
            };
            let position: Option<(DateTime<Utc>, Uuid)> = match after {
                Some(id) => Some(
                    sqlx::query_as("SELECT updated_at, id FROM feed_items WHERE id = $1")
                        .bind(id)
                        .fetch_optional(&mut *conn)
                        .await?
                        .ok_or(ChangeError::Missing)?,
                ),
                None => None,
            };
            let rows: Vec<ItemRow> = sqlx::query_as(select_items!(
                "AND ($1::text IS NULL OR position($1 IN lower(i.title)) > 0
                      OR position($1 IN lower(i.summary)) > 0)
                 AND ($2::text IS NULL OR i.status = $2)
                 AND ($3::boolean IS NULL OR (i.source_type = 'curated') = $3)
                 AND ($4::uuid IS NULL OR i.editorial_source_id = $4)
                 AND ($5::text IS NULL OR i.category_slug = $5)
                 AND ($6::timestamptz IS NULL OR (i.updated_at, i.id) < ($6, $7))
                 ORDER BY i.updated_at DESC, i.id DESC
                 LIMIT $8"
            ))
            .bind(needle(search))
            .bind(status)
            .bind(curated)
            .bind(source_id)
            .bind(category_slug)
            .bind(position.map(|(updated_at, _)| updated_at))
            .bind(position.map(|(_, id)| id))
            .bind(limit + 1)
            .fetch_all(conn)
            .await?;
            let (items, more) = page(rows, limit);
            Ok(json!({"items": items, "more": more}))
        }
        FeedRead::Item { item_id } => {
            let item: ItemRow = sqlx::query_as(select_items!("AND i.id = $1"))
                .bind(item_id)
                .fetch_optional(&mut *conn)
                .await?
                .ok_or(ChangeError::Missing)?;
            let history: Vec<RevisionRow> = sqlx::query_as(
                "SELECT revision, action, snapshot, actor_account_id, created_at
                 FROM feed_item_revisions WHERE item_id = $1
                 ORDER BY revision DESC LIMIT $2",
            )
            .bind(item_id)
            .bind(HISTORY_LIMIT)
            .fetch_all(conn)
            .await?;
            Ok(json!({"item": item, "history": history}))
        }
        FeedRead::Sources {} => {
            let sources: Vec<SourceRow> = sqlx::query_as(
                "SELECT s.id, s.name, s.role, s.description, s.url, s.active, s.revision,
                        count(i.id) AS posts
                 FROM feed_sources s LEFT JOIN feed_items i ON i.editorial_source_id = s.id
                 GROUP BY s.id ORDER BY s.active DESC, lower(s.name) LIMIT 200",
            )
            .fetch_all(conn)
            .await?;
            Ok(json!({"sources": sources}))
        }
        FeedRead::Categories {} => {
            let categories: Vec<CategoryRow> = sqlx::query_as(
                r#"SELECT c.slug, c.category_group AS "group", c.label_ru, c.label_en, c.active,
                          c.position, c.revision, count(i.id) AS posts
                   FROM feed_categories c
                   LEFT JOIN feed_items i ON i.category_slug = c.slug AND i.source_type <> 'org'
                   GROUP BY c.slug ORDER BY c.category_group, c.position, c.slug LIMIT 200"#,
            )
            .fetch_all(conn)
            .await?;
            Ok(json!({"categories": categories}))
        }
        FeedRead::Comments {
            search,
            hidden,
            after,
            limit,
        } => {
            let limit = limit.unwrap_or(50).clamp(1, 100);
            let position: Option<(DateTime<Utc>, Uuid)> = match after {
                Some(id) => Some(
                    sqlx::query_as(
                        "SELECT created_at, id FROM feed_comments
                         WHERE id = $1 AND visibility = 'public'",
                    )
                    .bind(id)
                    .fetch_optional(&mut *conn)
                    .await?
                    .ok_or(ChangeError::Missing)?,
                ),
                None => None,
            };
            let rows: Vec<CommentRow> = sqlx::query_as(
                "SELECT c.id, c.item_id, i.title AS item_title, c.author_name, c.body,
                        c.hidden_at IS NOT NULL AS hidden, c.created_at
                 FROM feed_comments c JOIN feed_items i ON i.id = c.item_id
                 WHERE c.visibility = 'public' AND i.source_type <> 'org'
                   AND ($1::text IS NULL OR position($1 IN lower(c.body)) > 0
                        OR position($1 IN lower(c.author_name)) > 0)
                   AND ($2::boolean IS NULL OR (c.hidden_at IS NOT NULL) = $2)
                   AND ($3::timestamptz IS NULL OR (c.created_at, c.id) < ($3, $4))
                 ORDER BY c.created_at DESC, c.id DESC
                 LIMIT $5",
            )
            .bind(needle(search))
            .bind(hidden)
            .bind(position.map(|(created_at, _)| created_at))
            .bind(position.map(|(_, id)| id))
            .bind(limit + 1)
            .fetch_all(conn)
            .await?;
            let (comments, more) = page(rows, limit);
            Ok(json!({"comments": comments, "more": more}))
        }
    }
}
