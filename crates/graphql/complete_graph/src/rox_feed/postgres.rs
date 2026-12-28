//! Postgres storage of Rox Feed for readers. Editing goes through the owner
//! boundary in `authentication_service`.

use chrono::{DateTime, Utc};
use rox_feed::{
    FeedChannel, FeedComment, FeedCommentView, FeedCommentVisibility, FeedItem, FeedItemStatus,
    apply_vote, parse_reaction, sanitize_comment_for_viewer,
    view::{FeedCategory, FeedItemView, FeedQuery, FeedReactionCount, FeedSource},
};
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

use super::{
    CreateFeedPostInput, RoxFeedApi, fallback_signature, invalid, item_not_found, map_feed_error,
    new_comment, new_post, parse_source_type, parse_visibility, source_type_str, storage_error,
    visibility_str,
};

/// Newest comments returned for one post.
const COMMENTS_LIMIT: i64 = 500;

/// Postgres-backed implementation of [`RoxFeedApi`] using non-macro SQLx queries.
pub struct PgRoxFeedService {
    /// Primary database connection pool.
    pool: PgPool,
}

/// A post joined with its source and what the viewer did with it.
#[derive(FromRow)]
struct ItemRow {
    /// Row id.
    id: Uuid,
    /// Kind of source: `rss`, `user` or `org`.
    source_type: String,
    /// Person or organization behind the post.
    source_id: Option<Uuid>,
    /// Name shown for the source.
    source_name: String,
    /// Domain shown for the source.
    domain: String,
    /// Group of the category.
    category_group: String,
    /// Category slug.
    category_slug: String,
    /// Title.
    title: String,
    /// Short text of the post.
    summary: String,
    /// Link to the original.
    url: Option<String>,
    /// Picture of the post.
    media_url: Option<String>,
    /// Author, when a person wrote it.
    author_id: Option<Uuid>,
    /// Name of the author.
    author_name: String,
    /// Votes up.
    upvotes: i64,
    /// Votes down.
    downvotes: i64,
    /// Counted views.
    views_count: i64,
    /// When the row was created.
    created_at: DateTime<Utc>,
    /// When the post was first published.
    published_at: DateTime<Utc>,
    /// Role of the editorial source.
    source_role: Option<String>,
    /// What the editorial source is.
    source_description: Option<String>,
    /// Page of the editorial source.
    source_url: Option<String>,
    /// The viewer's vote: 1, 0 or -1.
    viewer_vote: i16,
    /// Whether the viewer saved the post.
    viewer_bookmarked: bool,
    /// Comments the viewer may read.
    comments_count: i64,
}

impl ItemRow {
    /// The published post this row holds; every query here selects only those.
    fn into_view(self) -> async_graphql::Result<FeedItemView> {
        Ok(FeedItemView {
            source: self.source_role.map(|role| FeedSource {
                role,
                description: self.source_description.unwrap_or_default(),
                url: self.source_url,
            }),
            viewer_vote: self.viewer_vote as i8,
            viewer_bookmarked: self.viewer_bookmarked,
            comments_count: self.comments_count,
            reactions: Vec::new(),
            item: FeedItem {
                id: self.id,
                source_type: parse_source_type(&self.source_type)?,
                source_id: self.source_id,
                source_name: self.source_name,
                domain: self.domain,
                category_group: self.category_group,
                category_slug: self.category_slug,
                title: self.title,
                summary: self.summary,
                url: self.url,
                media_url: self.media_url,
                author_id: self.author_id,
                author_name: self.author_name,
                upvotes: self.upvotes,
                downvotes: self.downvotes,
                views_count: self.views_count,
                created_at: self.created_at,
                published_at: self.published_at,
                status: FeedItemStatus::Published,
            },
        })
    }
}

/// Selects posts the viewer (`$1`) may see, the SQL form of
/// [`FeedItem::visible_to`], narrowed by the literal `$filter`. Each feed gets
/// its own statement because its partial index is used only when the query
/// repeats the index predicate literally.
macro_rules! select_items {
    ($($filter:tt)+) => {
        concat!(
            r#"
            SELECT i.id, i.source_type, i.source_id, COALESCE(s.name, i.source_name) AS source_name,
                   i.domain, i.category_group, i.category_slug, i.title, i.summary, i.url,
                   i.media_url, i.author_id, i.author_name, i.upvotes, i.downvotes, i.views_count,
                   i.created_at, i.published_at,
                   s.role AS source_role, s.description AS source_description, s.url AS source_url,
                   COALESCE(v.direction, 0::smallint) AS viewer_vote,
                   EXISTS (SELECT 1 FROM feed_bookmarks b
                           WHERE b.item_id = i.id AND b.user_id = $1) AS viewer_bookmarked,
                   (SELECT count(*) FROM feed_comments c
                    WHERE c.item_id = i.id AND c.hidden_at IS NULL
                      AND (c.visibility = 'public' OR c.author_id = $1 OR i.author_id = $1)
                   ) AS comments_count
            FROM feed_items i
            LEFT JOIN feed_sources s ON s.id = i.editorial_source_id
            LEFT JOIN feed_votes v ON v.item_id = i.id AND v.user_id = $1
            WHERE i.status = 'published'
              AND (i.source_type <> 'org' OR i.author_id = $1)
              AND "#,
            $($filter)+
        )
    };
}

/// One page of a feed: `$2` source type, `$3` categories, `$4` to `$6` the
/// position after which it starts, `$7` its length.
macro_rules! select_page {
    ($feed:literal) => {
        select_items!(concat!(
            $feed,
            r#"
              AND ($2::text IS NULL OR i.source_type = $2)
              AND (cardinality($3::text[]) = 0 OR i.category_slug = ANY($3))
              AND ($4::int4 IS NULL OR (i.rank, i.published_at, i.id) < ($4, $5, $6))
            ORDER BY i.rank DESC, i.published_at DESC, i.id DESC
            LIMIT $7
            "#
        ))
    };
}

/// A page of the combined feed.
const PAGE_ALL: &str = select_page!("i.show_in_all");
/// A page of the Rox feed.
const PAGE_ROX: &str = select_page!("i.show_in_own AND i.source_type = 'curated'");
/// A page of the community feed.
const PAGE_COMMUNITY: &str = select_page!("i.show_in_own AND i.source_type <> 'curated'");
/// Saved posts stay reachable whatever feed they are shown in now.
const PAGE_BOOKMARKED: &str = select_page!(
    "i.id IN (SELECT saved.item_id FROM feed_bookmarks saved WHERE saved.user_id = $1)"
);
/// One published post by id.
const ONE_ITEM: &str = select_items!("i.id = $2");

impl PgRoxFeedService {
    /// Construct a Postgres Rox Feed service.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// One post as `viewer_id` sees it.
    async fn item(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<FeedItemView> {
        let row: ItemRow = sqlx::query_as(ONE_ITEM)
            .bind(viewer_id)
            .bind(item_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?
            .ok_or_else(item_not_found)?;
        let mut views = vec![row.into_view()?];
        self.add_reactions(viewer_id, &mut views).await?;
        views.pop().ok_or_else(item_not_found)
    }

    /// Fill in the reactions of a page of posts.
    async fn add_reactions(
        &self,
        viewer_id: Uuid,
        views: &mut [FeedItemView],
    ) -> async_graphql::Result<()> {
        let ids: Vec<Uuid> = views.iter().map(|view| view.item.id).collect();
        let rows: Vec<(Uuid, String, i64, bool)> = sqlx::query_as(
            r#"
            SELECT item_id, emoji, count(*), bool_or(user_id = $2)
            FROM feed_reactions
            WHERE item_id = ANY($1)
            GROUP BY item_id, emoji
            ORDER BY item_id, emoji
            "#,
        )
        .bind(ids)
        .bind(viewer_id)
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        for (item_id, emoji, count, mine) in rows {
            if let Some(view) = views.iter_mut().find(|view| view.item.id == item_id) {
                view.reactions
                    .push(FeedReactionCount { emoji, count, mine });
            }
        }
        Ok(())
    }

    /// The author of a post `viewer_id` may see; the SQL form of
    /// [`FeedItem::visible_to`].
    async fn visible_item_author(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
    ) -> async_graphql::Result<Option<Uuid>> {
        let mut conn = self.pool.acquire().await.map_err(storage_error)?;
        visible_item_author(&mut conn, viewer_id, item_id).await
    }
}

/// Refuses a post `viewer_id` may not see. A post withdrawn a moment later
/// keeps what was just written on it; the row itself is held by foreign keys.
async fn visible_item_author(
    conn: &mut PgConnection,
    viewer_id: Uuid,
    item_id: Uuid,
) -> async_graphql::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT author_id FROM feed_items
         WHERE id = $1 AND status = 'published' AND (source_type <> 'org' OR author_id = $2)",
    )
    .bind(item_id)
    .bind(viewer_id)
    .fetch_optional(conn)
    .await
    .map_err(storage_error)?
    .ok_or_else(item_not_found)
}

#[async_graphql::async_trait::async_trait]
impl RoxFeedApi for PgRoxFeedService {
    #[tracing::instrument(name = "feed.list_items", skip_all, fields(channel = ?query.channel, bookmarked_only = query.bookmarked_only, categories = query.category_slugs.len(), first_page = query.after.is_none(), returned = tracing::field::Empty))]
    async fn list_items(
        &self,
        viewer_id: Uuid,
        query: FeedQuery,
    ) -> async_graphql::Result<Vec<FeedItemView>> {
        let mut position: Option<(i32, DateTime<Utc>, Uuid)> = None;
        if let Some(after) = query.after {
            let found =
                sqlx::query_as("SELECT rank, published_at, id FROM feed_items WHERE id = $1")
                    .bind(after)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(storage_error)?;
            // Without its position the feed would start over and repeat posts.
            position = Some(found.ok_or_else(item_not_found)?);
        }
        let page = match (query.bookmarked_only, query.channel) {
            (true, _) => PAGE_BOOKMARKED,
            (false, FeedChannel::All) => PAGE_ALL,
            (false, FeedChannel::Rox) => PAGE_ROX,
            (false, FeedChannel::Community) => PAGE_COMMUNITY,
        };
        let rows: Vec<ItemRow> = sqlx::query_as(page)
            .bind(viewer_id)
            .bind(query.source_type.map(source_type_str))
            .bind(query.category_slugs)
            .bind(position.map(|(rank, _, _)| rank))
            .bind(position.map(|(_, published_at, _)| published_at))
            .bind(position.map(|(_, _, id)| id))
            .bind(query.limit.clamp(1, 100))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        tracing::Span::current().record("returned", rows.len());

        let mut views = rows
            .into_iter()
            .map(ItemRow::into_view)
            .collect::<async_graphql::Result<Vec<_>>>()?;
        if !views.is_empty() {
            self.add_reactions(viewer_id, &mut views).await?;
        }
        Ok(views)
    }

    async fn list_categories(&self) -> async_graphql::Result<Vec<FeedCategory>> {
        let rows: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
            r#"
            SELECT slug, category_group, label_ru, label_en
            FROM feed_categories
            WHERE active
            ORDER BY category_group, position, slug
            LIMIT 200
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(rows
            .into_iter()
            .map(|(slug, group, label_ru, label_en)| FeedCategory {
                slug,
                group,
                label_ru,
                label_en,
            })
            .collect())
    }

    async fn signature(&self, viewer: &RoxUserIdStr<'static>) -> async_graphql::Result<String> {
        let name: Option<String> = sqlx::query_scalar(
            r#"
            SELECT concat_ws(' ', NULLIF(info.first_name, 'N/A'), NULLIF(info.last_name, 'N/A'))
            FROM "User" u
            JOIN rox_user_info info ON info.rox_user_id = u.rox_user_id
            WHERE u.id = $1
            "#,
        )
        .bind(viewer.as_ref())
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(name
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| fallback_signature(viewer)))
    }

    #[tracing::instrument(name = "feed.create_post", skip_all, fields(item_id = tracing::field::Empty))]
    async fn create_post(
        &self,
        viewer_id: Uuid,
        author_name: String,
        mut input: CreateFeedPostInput,
    ) -> async_graphql::Result<FeedItemView> {
        input.category_group = sqlx::query_scalar(
            "SELECT category_group FROM feed_categories WHERE slug = $1 AND active",
        )
        .bind(&input.category_slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?
        .ok_or_else(|| invalid("unknown feed category"))?;
        let item = new_post(viewer_id, author_name, input)?;
        tracing::Span::current().record("item_id", tracing::field::display(item.id));

        sqlx::query(
            r#"
            INSERT INTO feed_items (
                id, source_type, source_id, source_name, domain, category_group, category_slug,
                title, summary, url, media_url, author_id, author_name, upvotes, downvotes,
                views_count, created_at, published_at, updated_at, status
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, 0, 0, 0, $14, $14, $14, $15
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
        .bind(item.created_at)
        .bind(item.status.as_str())
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;

        self.item(viewer_id, item.id).await
    }

    #[tracing::instrument(name = "feed.vote", skip_all, fields(item_id = %item_id))]
    async fn vote_item(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        direction: i8,
    ) -> async_graphql::Result<FeedItemView> {
        let mut tx = self.pool.begin().await.map_err(storage_error)?;
        let (mut upvotes, mut downvotes): (i64, i64) = sqlx::query_as(
            r#"
            SELECT upvotes, downvotes FROM feed_items
            WHERE id = $1 AND status = 'published' AND (source_type <> 'org' OR author_id = $2)
            FOR UPDATE
            "#,
        )
        .bind(item_id)
        .bind(viewer_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage_error)?
        .ok_or_else(item_not_found)?;
        let existing: Option<i16> = sqlx::query_scalar(
            "SELECT direction FROM feed_votes WHERE item_id = $1 AND user_id = $2",
        )
        .bind(item_id)
        .bind(viewer_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage_error)?;

        let next_vote = apply_vote(
            &mut upvotes,
            &mut downvotes,
            existing.map(|vote| vote as i8),
            direction,
        )
        .map_err(map_feed_error)?;

        match next_vote {
            Some(direction) => {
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
                .bind(i16::from(direction))
                .execute(&mut *tx)
                .await
                .map_err(storage_error)?;
            }
            None => {
                sqlx::query("DELETE FROM feed_votes WHERE item_id = $1 AND user_id = $2")
                    .bind(item_id)
                    .bind(viewer_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage_error)?;
            }
        }

        sqlx::query("UPDATE feed_items SET upvotes = $1, downvotes = $2 WHERE id = $3")
            .bind(upvotes)
            .bind(downvotes)
            .bind(item_id)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        tx.commit().await.map_err(storage_error)?;

        self.item(viewer_id, item_id).await
    }

    #[tracing::instrument(name = "feed.toggle_reaction", skip_all, fields(item_id = %item_id))]
    async fn toggle_reaction(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        emoji: String,
    ) -> async_graphql::Result<FeedItemView> {
        let emoji = parse_reaction(&emoji).map_err(map_feed_error)?;
        let mut tx = self.pool.begin().await.map_err(storage_error)?;
        visible_item_author(&mut tx, viewer_id, item_id).await?;
        let removed = sqlx::query(
            "DELETE FROM feed_reactions WHERE item_id = $1 AND user_id = $2 AND emoji = $3",
        )
        .bind(item_id)
        .bind(viewer_id)
        .bind(emoji)
        .execute(&mut *tx)
        .await
        .map_err(storage_error)?;
        if removed.rows_affected() == 0 {
            sqlx::query(
                "INSERT INTO feed_reactions (item_id, user_id, emoji) VALUES ($1, $2, $3)
                 ON CONFLICT DO NOTHING",
            )
            .bind(item_id)
            .bind(viewer_id)
            .bind(emoji)
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        }
        tx.commit().await.map_err(storage_error)?;
        self.item(viewer_id, item_id).await
    }

    #[tracing::instrument(name = "feed.record_view", skip_all, fields(item_id = %item_id, first_view = tracing::field::Empty))]
    async fn record_view(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<i64> {
        let mut tx = self.pool.begin().await.map_err(storage_error)?;
        visible_item_author(&mut tx, viewer_id, item_id).await?;
        let first = sqlx::query(
            "INSERT INTO feed_views (item_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(item_id)
        .bind(viewer_id)
        .execute(&mut *tx)
        .await
        .map_err(storage_error)?
        .rows_affected();
        tracing::Span::current().record("first_view", first > 0);
        let views = if first > 0 {
            "UPDATE feed_items SET views_count = views_count + 1 WHERE id = $1 RETURNING views_count"
        } else {
            "SELECT views_count FROM feed_items WHERE id = $1"
        };
        let views = sqlx::query_scalar(views)
            .bind(item_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage_error)?;
        tx.commit().await.map_err(storage_error)?;
        Ok(views)
    }

    #[tracing::instrument(name = "feed.toggle_bookmark", skip_all, fields(item_id = %item_id))]
    async fn toggle_bookmark(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<bool> {
        self.visible_item_author(viewer_id, item_id).await?;
        let deleted = sqlx::query("DELETE FROM feed_bookmarks WHERE item_id = $1 AND user_id = $2")
            .bind(item_id)
            .bind(viewer_id)
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        if deleted.rows_affected() > 0 {
            return Ok(false);
        }
        sqlx::query(
            "INSERT INTO feed_bookmarks (item_id, user_id, created_at) VALUES ($1, $2, now())
             ON CONFLICT DO NOTHING",
        )
        .bind(item_id)
        .bind(viewer_id)
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(true)
    }

    #[tracing::instrument(name = "feed.add_comment", skip_all, fields(item_id = %item_id))]
    async fn add_comment(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        author_name: String,
        body: String,
        visibility: FeedCommentVisibility,
    ) -> async_graphql::Result<FeedCommentView> {
        let comment = new_comment(viewer_id, item_id, author_name, &body, visibility)?;
        self.visible_item_author(viewer_id, item_id).await?;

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
        .map_err(storage_error)?;

        sanitize_comment_for_viewer(&comment, viewer_id, false)
            .ok_or_else(|| async_graphql::Error::new("comment could not be projected"))
    }

    #[tracing::instrument(name = "feed.list_comments", skip_all, fields(item_id = %item_id))]
    async fn list_comments(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        is_post_author_or_org_admin: bool,
    ) -> async_graphql::Result<Vec<FeedCommentView>> {
        let item_author_id = self.visible_item_author(viewer_id, item_id).await?;
        let is_author = is_post_author_or_org_admin || item_author_id == Some(viewer_id);

        // The newest ones, so that a long discussion keeps showing new replies.
        let rows: Vec<CommentRow> = sqlx::query_as(
            r#"
            SELECT id, item_id, author_id, author_name, body, visibility, created_at
            FROM feed_comments
            WHERE item_id = $1 AND hidden_at IS NULL
              AND ($2 OR visibility = 'public' OR author_id = $3)
            ORDER BY created_at DESC
            LIMIT $4
            "#,
        )
        .bind(item_id)
        .bind(is_author)
        .bind(viewer_id)
        .bind(COMMENTS_LIMIT)
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;

        let mut visible = Vec::with_capacity(rows.len());
        for row in rows.into_iter().rev() {
            let comment = row.into_comment()?;
            if let Some(view) = sanitize_comment_for_viewer(&comment, viewer_id, is_author) {
                visible.push(view);
            }
        }
        Ok(visible)
    }
}

/// A stored comment.
#[derive(FromRow)]
struct CommentRow {
    /// Row id.
    id: Uuid,
    /// Post the comment belongs to.
    item_id: Uuid,
    /// Author, when a person wrote it.
    author_id: Uuid,
    /// Name of the author.
    author_name: String,
    /// Text of the comment.
    body: String,
    /// Who may read the comment.
    visibility: String,
    /// When the row was created.
    created_at: DateTime<Utc>,
}

impl CommentRow {
    /// The stored comment as the domain type.
    fn into_comment(self) -> async_graphql::Result<FeedComment> {
        Ok(FeedComment {
            id: self.id,
            item_id: self.item_id,
            author_id: self.author_id,
            author_name: self.author_name,
            body: self.body,
            visibility: parse_visibility(&self.visibility)?,
            created_at: self.created_at,
        })
    }
}
