//! GraphQL transport adapter and Postgres service for Rox Feed.
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_graphql::{Context, ErrorExtensions, ID, InputObject, Object, SimpleObject};
use chrono::Utc;
use rox_feed::{
    FeedComment, FeedCommentView, FeedCommentVisibility, FeedError, FeedItem, FeedSourceType,
    apply_vote, sanitize_comment_for_viewer,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// GraphQL representation of a curated or community feed item.
#[derive(SimpleObject, Clone, Debug)]
pub struct GraphqlFeedItem {
    /// Stable identifier of the feed item.
    pub id: ID,
    /// Origin type (`curated`, `org`, or `user`).
    pub source_type: String,
    /// Optional owning organization or user ID.
    pub source_id: Option<ID>,
    /// Display source label.
    pub source_name: String,
    /// Source domain name.
    pub domain: String,
    /// Category group slug.
    pub category_group: String,
    /// Category slug.
    pub category_slug: String,
    /// Headline title.
    pub title: String,
    /// Concise summary body.
    pub summary: String,
    /// Optional external article URL.
    pub url: Option<String>,
    /// Optional preview image URL.
    pub media_url: Option<String>,
    /// Optional author ID.
    pub author_id: Option<ID>,
    /// Author display name.
    pub author_name: String,
    /// Net upvotes count.
    pub upvotes: i64,
    /// Net downvotes count.
    pub downvotes: i64,
    /// Computed score (`upvotes - downvotes`).
    pub score: i64,
    /// View count.
    pub views_count: i64,
    /// Creation timestamp in RFC 3339 format.
    pub created_at: String,
}

impl From<FeedItem> for GraphqlFeedItem {
    fn from(item: FeedItem) -> Self {
        let score = item.score();
        Self {
            id: item.id.into(),
            source_type: source_type_str(item.source_type).to_owned(),
            source_id: item.source_id.map(Into::into),
            source_name: item.source_name,
            domain: item.domain,
            category_group: item.category_group,
            category_slug: item.category_slug,
            title: item.title,
            summary: item.summary,
            url: item.url,
            media_url: item.media_url,
            author_id: item.author_id.map(Into::into),
            author_name: item.author_name,
            upvotes: item.upvotes,
            downvotes: item.downvotes,
            score,
            views_count: item.views_count,
            created_at: item.created_at.to_rfc3339(),
        }
    }
}

/// Sanitized GraphQL comment view respecting strict `private_anon` stripping.
#[derive(SimpleObject, Clone, Debug)]
pub struct GraphqlFeedComment {
    /// Stable comment identifier.
    pub id: ID,
    /// Target feed item identifier.
    pub item_id: ID,
    /// Author identifier (`null` for `private_anon` comments).
    pub author_id: Option<ID>,
    /// Author display name (`null` for `private_anon` comments).
    pub author_name: Option<String>,
    /// Comment body.
    pub body: String,
    /// Visibility mode (`public`, `private_named`, or `private_anon`).
    pub visibility: String,
    /// Creation timestamp in RFC 3339 format.
    pub created_at: String,
    /// Whether the current viewer authored this comment.
    pub is_own_comment: bool,
}

impl From<FeedCommentView> for GraphqlFeedComment {
    fn from(view: FeedCommentView) -> Self {
        Self {
            id: view.id.into(),
            item_id: view.item_id.into(),
            author_id: view.author_id.map(Into::into),
            author_name: view.author_name,
            body: view.body,
            visibility: visibility_str(view.visibility).to_owned(),
            created_at: view.created_at.to_rfc3339(),
            is_own_comment: view.is_own_comment,
        }
    }
}

/// Input for publishing a new community or org feed post.
#[derive(InputObject)]
pub struct CreateFeedPostInput {
    /// Origin type (`curated`, `org`, or `user`).
    pub source_type: String,
    /// Display source label.
    pub source_name: String,
    /// Category group slug.
    pub category_group: String,
    /// Category slug.
    pub category_slug: String,
    /// Headline title.
    pub title: String,
    /// Post summary text.
    pub summary: String,
    /// Optional external URL.
    pub url: Option<String>,
    /// Optional media URL.
    pub media_url: Option<String>,
    /// Author display name.
    pub author_name: String,
}

/// Input for applying a Reddit-style vote (`-1`, `0`, or `1`).
#[derive(InputObject)]
pub struct VoteFeedItemInput {
    /// Target feed item identifier.
    pub item_id: ID,
    /// Direction (`-1`, `0`, or `1`).
    pub direction: i32,
}

/// Input for posting a comment with explicit privacy visibility.
#[derive(InputObject)]
pub struct AddFeedCommentInput {
    /// Target feed item identifier.
    pub item_id: ID,
    /// Author display name.
    pub author_name: String,
    /// Comment text.
    pub body: String,
    /// Visibility (`public`, `private_named`, or `private_anon`).
    pub visibility: String,
}

/// Domain port for Rox Feed persistence and ACL-safe comment retrieval.
#[async_graphql::async_trait::async_trait]
pub trait RoxFeedApi: Send + Sync {
    /// List feed items optionally filtered by source type and category.
    async fn list_items(
        &self,
        source_type: Option<FeedSourceType>,
        category_slug: Option<String>,
        limit: i64,
    ) -> async_graphql::Result<Vec<FeedItem>>;

    /// Create a new feed item.
    async fn create_post(
        &self,
        viewer_id: Uuid,
        input: CreateFeedPostInput,
    ) -> async_graphql::Result<FeedItem>;

    /// Apply a vote (`-1`, `0`, or `1`) and return the updated item.
    async fn vote_item(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        direction: i8,
    ) -> async_graphql::Result<FeedItem>;

    /// Toggle bookmark status for the viewer and return the resulting bookmarked state.
    async fn toggle_bookmark(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<bool>;

    /// Insert a new comment and return its sanitized view for the author.
    async fn add_comment(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        author_name: String,
        body: String,
        visibility: FeedCommentVisibility,
    ) -> async_graphql::Result<FeedCommentView>;

    /// List comments sanitized strictly for `viewer_id` via [`sanitize_comment_for_viewer`].
    async fn list_comments(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        is_post_author_or_org_admin: bool,
    ) -> async_graphql::Result<Vec<FeedCommentView>>;
}

/// Convert [`FeedSourceType`] to its persisted string key.
fn source_type_str(value: FeedSourceType) -> &'static str {
    match value {
        FeedSourceType::Curated => "curated",
        FeedSourceType::Org => "org",
        FeedSourceType::User => "user",
    }
}

/// Parse a source type string.
fn parse_source_type(raw: &str) -> async_graphql::Result<FeedSourceType> {
    match raw {
        "curated" => Ok(FeedSourceType::Curated),
        "org" => Ok(FeedSourceType::Org),
        "user" => Ok(FeedSourceType::User),
        other => Err(async_graphql::Error::new(format!(
            "invalid feed source_type: {other}"
        ))
        .extend_with(|_, ext| ext.set("code", "INVALID"))),
    }
}

/// Convert [`FeedCommentVisibility`] to its persisted string key.
fn visibility_str(value: FeedCommentVisibility) -> &'static str {
    match value {
        FeedCommentVisibility::Public => "public",
        FeedCommentVisibility::PrivateNamed => "private_named",
        FeedCommentVisibility::PrivateAnon => "private_anon",
    }
}

/// Parse a comment visibility string.
fn parse_visibility(raw: &str) -> async_graphql::Result<FeedCommentVisibility> {
    match raw {
        "public" => Ok(FeedCommentVisibility::Public),
        "private_named" => Ok(FeedCommentVisibility::PrivateNamed),
        "private_anon" => Ok(FeedCommentVisibility::PrivateAnon),
        other => Err(async_graphql::Error::new(format!(
            "invalid comment visibility: {other}"
        ))
        .extend_with(|_, ext| ext.set("code", "INVALID"))),
    }
}

/// Map a domain [`FeedError`] to a GraphQL error.
fn map_feed_error(err: FeedError) -> async_graphql::Error {
    async_graphql::Error::new(err.to_string()).extend_with(|_, ext| ext.set("code", "INVALID"))
}

/// Parse a GraphQL ID into a UUID.
fn parse_uuid(id: &ID, label: &str) -> async_graphql::Result<Uuid> {
    Uuid::parse_str(id.as_str()).map_err(|_| {
        async_graphql::Error::new(format!("invalid {label} ID"))
            .extend_with(|_, ext| ext.set("code", "INVALID"))
    })
}

/// Resolve the authenticated viewer ID from GraphQL context.
fn viewer_uuid(ctx: &Context<'_>) -> async_graphql::Result<Uuid> {
    let user_id = ctx
        .data_opt::<macro_user_id::user_id::MacroUserIdStr<'static>>()
        .ok_or_else(|| {
            async_graphql::Error::new("authentication required")
                .extend_with(|_, ext| ext.set("code", "UNAUTHENTICATED"))
        })?;
    let raw: &str = user_id.as_ref();
    Ok(Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::new_v5(&Uuid::NAMESPACE_OID, raw.as_bytes())))
}

/// Postgres-backed implementation of [`RoxFeedApi`] using non-macro SQLx queries.
pub struct PgRoxFeedService {
    /// Primary database connection pool.
    pool: PgPool,
}

impl PgRoxFeedService {
    /// Construct a Postgres Rox Feed service.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Map a Postgres row into a domain [`FeedItem`].
fn row_to_feed_item(row: &sqlx::postgres::PgRow) -> async_graphql::Result<FeedItem> {
    let source_raw: String = row
        .try_get("source_type")
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;
    Ok(FeedItem {
        id: row
            .try_get("id")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        source_type: parse_source_type(&source_raw)?,
        source_id: row
            .try_get("source_id")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        source_name: row
            .try_get("source_name")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        domain: row
            .try_get("domain")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        category_group: row
            .try_get("category_group")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        category_slug: row
            .try_get("category_slug")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        summary: row
            .try_get("summary")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        url: row
            .try_get("url")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        media_url: row
            .try_get("media_url")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        author_id: row
            .try_get("author_id")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        author_name: row
            .try_get("author_name")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        upvotes: row
            .try_get("upvotes")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        downvotes: row
            .try_get("downvotes")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        views_count: row
            .try_get("views_count")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
    })
}

/// Map a Postgres row into a domain [`FeedComment`].
fn row_to_feed_comment(row: &sqlx::postgres::PgRow) -> async_graphql::Result<FeedComment> {
    let vis_raw: String = row
        .try_get("visibility")
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;
    Ok(FeedComment {
        id: row
            .try_get("id")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        item_id: row
            .try_get("item_id")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        author_id: row
            .try_get("author_id")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        author_name: row
            .try_get("author_name")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        body: row
            .try_get("body")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
        visibility: parse_visibility(&vis_raw)?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| async_graphql::Error::new(e.to_string()))?,
    })
}

#[async_graphql::async_trait::async_trait]
impl RoxFeedApi for PgRoxFeedService {
    async fn list_items(
        &self,
        source_type: Option<FeedSourceType>,
        category_slug: Option<String>,
        limit: i64,
    ) -> async_graphql::Result<Vec<FeedItem>> {
        let bounded = limit.clamp(1, 100);
        let rows = sqlx::query(
            r#"
            SELECT id, source_type, source_id, source_name, domain, category_group, category_slug,
                   title, summary, url, media_url, author_id, author_name, upvotes, downvotes,
                   views_count, created_at
            FROM feed_items
            WHERE ($1::TEXT IS NULL OR source_type = $1)
              AND ($2::TEXT IS NULL OR category_slug = $2)
            ORDER BY created_at DESC
            LIMIT $3
            "#,
        )
        .bind(source_type.map(source_type_str))
        .bind(category_slug)
        .bind(bounded)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        rows.iter().map(row_to_feed_item).collect()
    }

    async fn create_post(
        &self,
        viewer_id: Uuid,
        input: CreateFeedPostInput,
    ) -> async_graphql::Result<FeedItem> {
        let title = input.title.trim();
        let summary = input.summary.trim();
        if title.is_empty() {
            return Err(async_graphql::Error::new("post title cannot be empty")
                .extend_with(|_, ext| ext.set("code", "INVALID")));
        }
        let source_type = parse_source_type(&input.source_type)?;
        let domain = input
            .url
            .as_deref()
            .and_then(|u| u.split("://").nth(1))
            .and_then(|rest| rest.split('/').next())
            .unwrap_or("rox.one")
            .to_owned();

        let item = FeedItem {
            id: Uuid::now_v7(),
            source_type,
            source_id: Some(viewer_id),
            source_name: input.source_name,
            domain,
            category_group: input.category_group,
            category_slug: input.category_slug,
            title: title.to_owned(),
            summary: summary.to_owned(),
            url: input.url,
            media_url: input.media_url,
            author_id: Some(viewer_id),
            author_name: input.author_name,
            upvotes: 0,
            downvotes: 0,
            views_count: 0,
            created_at: Utc::now(),
        };

        sqlx::query(
            r#"
            INSERT INTO feed_items (
                id, source_type, source_id, source_name, domain, category_group, category_slug,
                title, summary, url, media_url, author_id, author_name, upvotes, downvotes,
                views_count, created_at
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7,
                $8, $9, $10, $11, $12, $13, $14, $15,
                $16, $17
            )
            "#,
        )
        .bind(item.id)
        .bind(source_type_str(item.source_type))
        .bind(item.source_id)
        .bind(&item.source_name)
        .bind(&item.domain)
        .bind(&item.category_group)
        .bind(&item.category_slug)
        .bind(&item.title)
        .bind(&item.summary)
        .bind(&item.url)
        .bind(&item.media_url)
        .bind(item.author_id)
        .bind(&item.author_name)
        .bind(item.upvotes)
        .bind(item.downvotes)
        .bind(item.views_count)
        .bind(item.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        Ok(item)
    }

    async fn vote_item(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        direction: i8,
    ) -> async_graphql::Result<FeedItem> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let row = sqlx::query(
            r#"
            SELECT id, source_type, source_id, source_name, domain, category_group, category_slug,
                   title, summary, url, media_url, author_id, author_name, upvotes, downvotes,
                   views_count, created_at
            FROM feed_items
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(item_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?
        .ok_or_else(|| {
            async_graphql::Error::new("feed item not found")
                .extend_with(|_, ext| ext.set("code", "NOT_FOUND"))
        })?;

        let mut item = row_to_feed_item(&row)?;
        let existing: Option<i16> = sqlx::query_scalar(
            "SELECT direction FROM feed_votes WHERE item_id = $1 AND user_id = $2",
        )
        .bind(item_id)
        .bind(viewer_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let next_vote = apply_vote(
            &mut item.upvotes,
            &mut item.downvotes,
            existing.map(|v| v as i8),
            direction,
        )
        .map_err(map_feed_error)?;

        match next_vote {
            Some(dir) => {
                sqlx::query(
                    r#"
                    INSERT INTO feed_votes (item_id, user_id, direction, updated_at)
                    VALUES ($1, $2, $3, now())
                    ON CONFLICT (item_id, user_id)
                    DO UPDATE SET direction = EXCLUDED.direction, updated_at = now()
                    "#,
                )
                .bind(item_id)
                .bind(viewer_id)
                .bind(i16::from(dir))
                .execute(&mut *tx)
                .await
                .map_err(|e| async_graphql::Error::new(e.to_string()))?;
            }
            None => {
                sqlx::query("DELETE FROM feed_votes WHERE item_id = $1 AND user_id = $2")
                    .bind(item_id)
                    .bind(viewer_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| async_graphql::Error::new(e.to_string()))?;
            }
        }

        sqlx::query("UPDATE feed_items SET upvotes = $1, downvotes = $2 WHERE id = $3")
            .bind(item.upvotes)
            .bind(item.downvotes)
            .bind(item_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        Ok(item)
    }

    async fn toggle_bookmark(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<bool> {
        let deleted =
            sqlx::query("DELETE FROM feed_bookmarks WHERE item_id = $1 AND user_id = $2")
                .bind(item_id)
                .bind(viewer_id)
                .execute(&self.pool)
                .await
                .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        if deleted.rows_affected() > 0 {
            return Ok(false);
        }
        sqlx::query(
            "INSERT INTO feed_bookmarks (item_id, user_id, created_at) VALUES ($1, $2, now())",
        )
        .bind(item_id)
        .bind(viewer_id)
        .execute(&self.pool)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;
        Ok(true)
    }

    async fn add_comment(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        author_name: String,
        body: String,
        visibility: FeedCommentVisibility,
    ) -> async_graphql::Result<FeedCommentView> {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return Err(map_feed_error(FeedError::EmptyCommentBody));
        }
        let comment = FeedComment {
            id: Uuid::now_v7(),
            item_id,
            author_id: viewer_id,
            author_name,
            body: trimmed.to_owned(),
            visibility,
            created_at: Utc::now(),
        };

        sqlx::query(
            r#"
            INSERT INTO feed_comments (id, item_id, author_id, author_name, body, visibility, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(comment.id)
        .bind(comment.item_id)
        .bind(comment.author_id)
        .bind(&comment.author_name)
        .bind(&comment.body)
        .bind(visibility_str(comment.visibility))
        .bind(comment.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        sanitize_comment_for_viewer(&comment, viewer_id, false)
            .ok_or_else(|| async_graphql::Error::new("comment could not be projected"))
    }

    async fn list_comments(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        is_post_author_or_org_admin: bool,
    ) -> async_graphql::Result<Vec<FeedCommentView>> {
        let item_author_id: Option<Uuid> =
            sqlx::query_scalar("SELECT author_id FROM feed_items WHERE id = $1")
                .bind(item_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| async_graphql::Error::new(e.to_string()))?
                .flatten();
        let is_author = is_post_author_or_org_admin || item_author_id == Some(viewer_id);

        let rows = sqlx::query(
            r#"
            SELECT id, item_id, author_id, author_name, body, visibility, created_at
            FROM feed_comments
            WHERE item_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(item_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| async_graphql::Error::new(e.to_string()))?;

        let mut visible = Vec::with_capacity(rows.len());
        for row in &rows {
            let comment = row_to_feed_comment(row)?;
            if let Some(view) = sanitize_comment_for_viewer(&comment, viewer_id, is_author) {
                visible.push(view);
            }
        }
        Ok(visible)
    }
}

/// In-memory [`RoxFeedApi`] implementation for unit and ACL schema tests.
#[derive(Default)]
pub struct InMemoryRoxFeedService {
    /// Stored feed items.
    items: Mutex<Vec<FeedItem>>,
    /// Stored votes keyed by `(item_id, user_id)`.
    votes: Mutex<HashMap<(Uuid, Uuid), i8>>,
    /// Stored bookmarks keyed by `(item_id, user_id)`.
    bookmarks: Mutex<HashSet<(Uuid, Uuid)>>,
    /// Stored comments.
    comments: Mutex<Vec<FeedComment>>,
}

#[async_graphql::async_trait::async_trait]
impl RoxFeedApi for InMemoryRoxFeedService {
    async fn list_items(
        &self,
        source_type: Option<FeedSourceType>,
        category_slug: Option<String>,
        limit: i64,
    ) -> async_graphql::Result<Vec<FeedItem>> {
        let guard = self.items.lock().expect("items lock");
        let filtered = guard
            .iter()
            .filter(|i| source_type.is_none_or(|st| i.source_type == st))
            .filter(|i| {
                category_slug
                    .as_deref()
                    .is_none_or(|slug| i.category_slug == slug)
            })
            .take(limit.clamp(1, 100) as usize)
            .cloned()
            .collect();
        Ok(filtered)
    }

    async fn create_post(
        &self,
        viewer_id: Uuid,
        input: CreateFeedPostInput,
    ) -> async_graphql::Result<FeedItem> {
        let source_type = parse_source_type(&input.source_type)?;
        let item = FeedItem {
            id: Uuid::now_v7(),
            source_type,
            source_id: Some(viewer_id),
            source_name: input.source_name,
            domain: "rox.one".to_owned(),
            category_group: input.category_group,
            category_slug: input.category_slug,
            title: input.title,
            summary: input.summary,
            url: input.url,
            media_url: input.media_url,
            author_id: Some(viewer_id),
            author_name: input.author_name,
            upvotes: 0,
            downvotes: 0,
            views_count: 0,
            created_at: Utc::now(),
        };
        self.items.lock().expect("items lock").push(item.clone());
        Ok(item)
    }

    async fn vote_item(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        direction: i8,
    ) -> async_graphql::Result<FeedItem> {
        let mut items = self.items.lock().expect("items lock");
        let item = items
            .iter_mut()
            .find(|i| i.id == item_id)
            .ok_or_else(|| async_graphql::Error::new("feed item not found"))?;
        let mut votes = self.votes.lock().expect("votes lock");
        let prev = votes.get(&(item_id, viewer_id)).copied();
        let next = apply_vote(&mut item.upvotes, &mut item.downvotes, prev, direction)
            .map_err(map_feed_error)?;
        match next {
            Some(dir) => {
                votes.insert((item_id, viewer_id), dir);
            }
            None => {
                votes.remove(&(item_id, viewer_id));
            }
        }
        Ok(item.clone())
    }

    async fn toggle_bookmark(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<bool> {
        let mut guard = self.bookmarks.lock().expect("bookmarks lock");
        if guard.remove(&(item_id, viewer_id)) {
            Ok(false)
        } else {
            guard.insert((item_id, viewer_id));
            Ok(true)
        }
    }

    async fn add_comment(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        author_name: String,
        body: String,
        visibility: FeedCommentVisibility,
    ) -> async_graphql::Result<FeedCommentView> {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return Err(map_feed_error(FeedError::EmptyCommentBody));
        }
        let comment = FeedComment {
            id: Uuid::now_v7(),
            item_id,
            author_id: viewer_id,
            author_name,
            body: trimmed.to_owned(),
            visibility,
            created_at: Utc::now(),
        };
        self.comments
            .lock()
            .expect("comments lock")
            .push(comment.clone());
        sanitize_comment_for_viewer(&comment, viewer_id, false)
            .ok_or_else(|| async_graphql::Error::new("comment projection failed"))
    }

    async fn list_comments(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        is_post_author_or_org_admin: bool,
    ) -> async_graphql::Result<Vec<FeedCommentView>> {
        let item_author_id = self
            .items
            .lock()
            .expect("items lock")
            .iter()
            .find(|i| i.id == item_id)
            .and_then(|i| i.author_id);
        let is_author = is_post_author_or_org_admin || item_author_id == Some(viewer_id);

        let guard = self.comments.lock().expect("comments lock");
        Ok(guard
            .iter()
            .filter(|c| c.item_id == item_id)
            .filter_map(|c| sanitize_comment_for_viewer(c, viewer_id, is_author))
            .collect())
    }
}

/// Resolve the request-scoped [`RoxFeedApi`] from GraphQL context.
fn service(ctx: &Context<'_>) -> async_graphql::Result<Arc<dyn RoxFeedApi>> {
    Ok(ctx.data::<Arc<dyn RoxFeedApi>>()?.clone())
}

/// Query resolver helper returning feed items.
pub async fn list_feed_items(
    ctx: &Context<'_>,
    source_type: Option<String>,
    category_slug: Option<String>,
    limit: Option<i32>,
) -> async_graphql::Result<Vec<GraphqlFeedItem>> {
    let parsed_source = source_type
        .as_deref()
        .map(parse_source_type)
        .transpose()?;
    let items = service(ctx)?
        .list_items(parsed_source, category_slug, i64::from(limit.unwrap_or(50)))
        .await?;
    Ok(items.into_iter().map(Into::into).collect())
}

/// Query resolver helper returning ACL-sanitized comments for a feed item.
pub async fn list_feed_comments(
    ctx: &Context<'_>,
    item_id: ID,
) -> async_graphql::Result<Vec<GraphqlFeedComment>> {
    let viewer_id = viewer_uuid(ctx)?;
    let iid = parse_uuid(&item_id, "feed item")?;
    let comments = service(ctx)?.list_comments(viewer_id, iid, false).await?;
    Ok(comments.into_iter().map(Into::into).collect())
}

/// GraphQL mutation root exposing Rox Feed mutations.
#[derive(Default)]
pub struct RoxFeedMutationRoot;

#[Object]
impl RoxFeedMutationRoot {
    /// Publish a new post in Rox Feed.
    async fn create_feed_post(
        &self,
        ctx: &Context<'_>,
        input: CreateFeedPostInput,
    ) -> async_graphql::Result<GraphqlFeedItem> {
        let viewer_id = viewer_uuid(ctx)?;
        let item = service(ctx)?.create_post(viewer_id, input).await?;
        Ok(item.into())
    }

    /// Apply a Reddit-style vote (`-1`, `0`, or `1`) on a feed item.
    async fn vote_feed_item(
        &self,
        ctx: &Context<'_>,
        input: VoteFeedItemInput,
    ) -> async_graphql::Result<GraphqlFeedItem> {
        let viewer_id = viewer_uuid(ctx)?;
        let iid = parse_uuid(&input.item_id, "feed item")?;
        let direction = i8::try_from(input.direction).map_err(|_| {
            map_feed_error(FeedError::InvalidVoteDirection(
                input.direction.clamp(i8::MIN as i32, i8::MAX as i32) as i8,
            ))
        })?;
        let item = service(ctx)?.vote_item(viewer_id, iid, direction).await?;
        Ok(item.into())
    }

    /// Toggle bookmark status on a feed item for the current user.
    async fn toggle_feed_bookmark(
        &self,
        ctx: &Context<'_>,
        item_id: ID,
    ) -> async_graphql::Result<bool> {
        let viewer_id = viewer_uuid(ctx)?;
        let iid = parse_uuid(&item_id, "feed item")?;
        service(ctx)?.toggle_bookmark(viewer_id, iid).await
    }

    /// Add a comment with strict privacy visibility (`public`, `private_named`, `private_anon`).
    async fn add_feed_comment(
        &self,
        ctx: &Context<'_>,
        input: AddFeedCommentInput,
    ) -> async_graphql::Result<GraphqlFeedComment> {
        let viewer_id = viewer_uuid(ctx)?;
        let iid = parse_uuid(&input.item_id, "feed item")?;
        let visibility = parse_visibility(&input.visibility)?;
        let view = service(ctx)?
            .add_comment(viewer_id, iid, input.author_name, input.body, visibility)
            .await?;
        Ok(view.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_graphql::{EmptySubscription, Schema};
    use macro_user_id::user_id::MacroUserIdStr;

    struct QueryRoot;

    #[Object]
    impl QueryRoot {
        async fn rox_feed_items(
            &self,
            ctx: &Context<'_>,
            source_type: Option<String>,
            category_slug: Option<String>,
            limit: Option<i32>,
        ) -> async_graphql::Result<Vec<GraphqlFeedItem>> {
            list_feed_items(ctx, source_type, category_slug, limit).await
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
            .data(MacroUserIdStr::try_from_email("alice@example.com").unwrap())
            .finish();

        let created = author_schema
            .execute(
                r#"mutation { createFeedPost(input: { sourceType: "org", sourceName: "Rox", categoryGroup: "topic", categorySlug: "ai", title: "Release", summary: "Details", authorName: "Alice" }) { id } }"#,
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
            .data(MacroUserIdStr::try_from_email("bob@example.com").unwrap())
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
        assert_eq!(bob_named["authorName"], "Bob");
        let bob_anon = author_list
            .iter()
            .find(|c| c["body"] == "Anon private")
            .expect("anon comment");
        assert!(bob_anon["authorId"].is_null());
        assert!(bob_anon["authorName"].is_null());

        let third_schema = Schema::build(QueryRoot, RoxFeedMutationRoot, EmptySubscription)
            .data(svc)
            .data(MacroUserIdStr::try_from_email("carol@example.com").unwrap())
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
}
