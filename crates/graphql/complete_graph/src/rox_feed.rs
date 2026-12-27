//! GraphQL transport adapter and Postgres service for Rox Feed.
mod in_memory;
mod postgres;

use std::sync::Arc;

use async_graphql::{Context, ErrorExtensions, ID, InputObject, Object, SimpleObject};
use chrono::Utc;
use rox_feed::{
    FeedChannel, FeedComment, FeedCommentView, FeedCommentVisibility, FeedError, FeedItem,
    FeedItemStatus, FeedSourceType, parse_feed_body, parse_feed_link, parse_feed_title,
    view::{FeedCategory, FeedItemView, FeedQuery, FeedReactionCount},
};
use rox_user_id::{email::ReadEmailParts, user_id::RoxUserIdStr};
use uuid::Uuid;

pub use in_memory::InMemoryRoxFeedService;
pub use postgres::PgRoxFeedService;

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
    /// When the post was first published, in RFC 3339 format.
    pub published_at: String,
    /// What the source is: `rox` for Rox's own editors, `external` for an
    /// outside publication, `partner` for a partner. `null` for a community
    /// post, whose source is its author.
    pub source_role: Option<String>,
    /// The editors' description of the source.
    pub source_description: Option<String>,
    /// The source's own site.
    pub source_url: Option<String>,
    /// The viewer's vote: `-1`, `0` or `1`.
    pub viewer_vote: i32,
    /// Whether the viewer saved the post.
    pub viewer_bookmarked: bool,
    /// Comments the viewer can read.
    pub comments_count: i64,
    /// Reactions left on the post; an emoji nobody used is absent.
    pub reactions: Vec<GraphqlFeedReaction>,
}

/// How many people left one reaction on a post.
#[derive(SimpleObject, Clone, Debug)]
pub struct GraphqlFeedReaction {
    /// The emoji.
    pub emoji: String,
    /// How many people left it.
    pub count: i64,
    /// Whether the viewer is among them.
    pub mine: bool,
}

impl From<FeedReactionCount> for GraphqlFeedReaction {
    fn from(reaction: FeedReactionCount) -> Self {
        Self {
            emoji: reaction.emoji,
            count: reaction.count,
            mine: reaction.mine,
        }
    }
}

/// A category posts are filed under.
#[derive(SimpleObject, Clone, Debug)]
pub struct GraphqlFeedCategory {
    /// Stable key, as in `GraphqlFeedItem.categorySlug`.
    pub slug: String,
    /// `topic`, `department`, `industry` or `everyday_life`.
    pub group: String,
    /// Russian name; `null` when the client translates the slug itself.
    pub label_ru: Option<String>,
    /// English name; `null` when the client translates the slug itself.
    pub label_en: Option<String>,
}

impl From<FeedCategory> for GraphqlFeedCategory {
    fn from(category: FeedCategory) -> Self {
        Self {
            slug: category.slug,
            group: category.group,
            label_ru: category.label_ru,
            label_en: category.label_en,
        }
    }
}

impl From<FeedItemView> for GraphqlFeedItem {
    fn from(view: FeedItemView) -> Self {
        let FeedItemView {
            item,
            source,
            viewer_vote,
            viewer_bookmarked,
            comments_count,
            reactions,
        } = view;
        let (source_role, source_description, source_url) = match source {
            Some(source) => (Some(source.role), Some(source.description), source.url),
            None => (None, None, None),
        };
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
            published_at: item.published_at.to_rfc3339(),
            source_role,
            source_description,
            source_url,
            viewer_vote: viewer_vote.into(),
            viewer_bookmarked,
            comments_count,
            reactions: reactions.into_iter().map(Into::into).collect(),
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
    /// Display source label. Ignored for a `user` post, which is labelled with
    /// the author's profile name.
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
    /// Ignored: the server signs with the caller's profile name. Kept because
    /// deployed clients send it.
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
    /// Ignored: the server signs with the caller's profile name. Kept because
    /// deployed clients send it.
    pub author_name: String,
    /// Comment text.
    pub body: String,
    /// Visibility (`public`, `private_named`, or `private_anon`).
    pub visibility: String,
}

/// Domain port for Rox Feed persistence and ACL-safe comment retrieval.
#[async_graphql::async_trait::async_trait]
pub trait RoxFeedApi: Send + Sync {
    /// One page of the published items `viewer_id` may see, in feed order.
    async fn list_items(
        &self,
        viewer_id: Uuid,
        query: FeedQuery,
    ) -> async_graphql::Result<Vec<FeedItemView>>;

    /// The categories a post can be filed under now.
    async fn list_categories(&self) -> async_graphql::Result<Vec<FeedCategory>>;

    /// The name `viewer` signs posts and comments with: their profile name, or
    /// the mailbox part of their address when they set none.
    async fn signature(&self, viewer: &RoxUserIdStr<'static>) -> async_graphql::Result<String>;

    /// Create a new feed item signed `author_name`.
    async fn create_post(
        &self,
        viewer_id: Uuid,
        author_name: String,
        input: CreateFeedPostInput,
    ) -> async_graphql::Result<FeedItemView>;

    /// Apply a vote (`-1`, `0`, or `1`) and return the updated item.
    async fn vote_item(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        direction: i8,
    ) -> async_graphql::Result<FeedItemView>;

    /// Add the viewer's reaction, or take it back, and return the updated item.
    async fn toggle_reaction(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        emoji: String,
    ) -> async_graphql::Result<FeedItemView>;

    /// Count the viewer once among those who opened the item and return the count.
    async fn record_view(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<i64>;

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
        other => Err(invalid(format!("invalid feed source_type: {other}"))),
    }
}

/// Parse the name of a feed.
fn parse_channel(raw: &str) -> async_graphql::Result<FeedChannel> {
    match raw {
        "all" => Ok(FeedChannel::All),
        "rox" => Ok(FeedChannel::Rox),
        "community" => Ok(FeedChannel::Community),
        other => Err(invalid(format!("invalid feed: {other}"))),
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
        other => Err(invalid(format!("invalid comment visibility: {other}"))),
    }
}

/// Map a domain [`FeedError`] to a GraphQL error.
fn map_feed_error(err: FeedError) -> async_graphql::Error {
    invalid(err.to_string())
}

/// The answer to a request the caller has to correct.
fn invalid(message: impl Into<String>) -> async_graphql::Error {
    async_graphql::Error::new(message).extend_with(|_, ext| ext.set("code", "INVALID"))
}

/// Log a database failure and answer without its text.
///
/// Logs the message alone: the `Debug` form can quote the refused row, which
/// holds what a person wrote.
fn storage_error(error: sqlx::Error) -> async_graphql::Error {
    tracing::error!(error = %error, "feed storage failed");
    async_graphql::Error::new("feed storage failed")
        .extend_with(|_, ext| ext.set("code", "INTERNAL"))
}

/// The answer for a post that is missing or that the viewer may not see.
fn item_not_found() -> async_graphql::Error {
    async_graphql::Error::new("feed item not found")
        .extend_with(|_, ext| ext.set("code", "NOT_FOUND"))
}

/// The signature of a person without a profile name, as for channel senders.
fn fallback_signature(viewer: &RoxUserIdStr<'_>) -> String {
    viewer.email_part().local_part().to_string()
}

/// Build the post `viewer_id` asked to publish, refusing what they may not.
fn new_post(
    viewer_id: Uuid,
    author_name: String,
    input: CreateFeedPostInput,
) -> async_graphql::Result<FeedItem> {
    let title = parse_feed_title(&input.title).map_err(map_feed_error)?;
    let summary = parse_feed_body(&input.summary).map_err(map_feed_error)?;
    let source_type = parse_source_type(&input.source_type)?;
    source_type.ensure_publishable().map_err(map_feed_error)?;
    let link = |raw: Option<String>| {
        raw.as_deref()
            .map(parse_feed_link)
            .transpose()
            .map_err(map_feed_error)
    };
    let url = link(input.url)?;
    let media_url = link(input.media_url)?;
    let domain = url
        .as_ref()
        .and_then(|url| url.host_str())
        .unwrap_or("rox.one")
        .to_owned();

    let source_name = match source_type {
        FeedSourceType::User => author_name.clone(),
        FeedSourceType::Org | FeedSourceType::Curated => input.source_name,
    };

    let now = Utc::now();
    Ok(FeedItem {
        id: Uuid::now_v7(),
        source_type,
        source_id: Some(viewer_id),
        source_name,
        domain,
        category_group: input.category_group,
        category_slug: input.category_slug,
        title,
        summary,
        url: url.map(String::from),
        media_url: media_url.map(String::from),
        author_id: Some(viewer_id),
        author_name,
        upvotes: 0,
        downvotes: 0,
        views_count: 0,
        created_at: now,
        published_at: now,
        status: FeedItemStatus::Published,
    })
}

/// Build a comment signed `author_name`, refusing an empty or overlong one.
fn new_comment(
    viewer_id: Uuid,
    item_id: Uuid,
    author_name: String,
    body: &str,
    visibility: FeedCommentVisibility,
) -> async_graphql::Result<FeedComment> {
    let body = parse_feed_body(body).map_err(map_feed_error)?;
    if body.is_empty() {
        return Err(map_feed_error(FeedError::EmptyCommentBody));
    }
    Ok(FeedComment {
        id: Uuid::now_v7(),
        item_id,
        author_id: viewer_id,
        author_name,
        body,
        visibility,
        created_at: Utc::now(),
    })
}

/// Parse a GraphQL ID into a UUID.
fn parse_uuid(id: &ID, label: &str) -> async_graphql::Result<Uuid> {
    Uuid::parse_str(id.as_str()).map_err(|_| {
        async_graphql::Error::new(format!("invalid {label} ID"))
            .extend_with(|_, ext| ext.set("code", "INVALID"))
    })
}

/// Resolve the authenticated viewer from GraphQL context.
fn viewer<'a>(ctx: &Context<'a>) -> async_graphql::Result<&'a RoxUserIdStr<'static>> {
    ctx.data_opt::<RoxUserIdStr<'static>>().ok_or_else(|| {
        async_graphql::Error::new("authentication required")
            .extend_with(|_, ext| ext.set("code", "UNAUTHENTICATED"))
    })
}

/// Resolve the authenticated viewer ID from GraphQL context.
fn viewer_uuid(ctx: &Context<'_>) -> async_graphql::Result<Uuid> {
    let raw: &str = viewer(ctx)?.as_ref();
    Ok(Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::new_v5(&Uuid::NAMESPACE_OID, raw.as_bytes())))
}

/// Resolve the request-scoped [`RoxFeedApi`] from GraphQL context.
fn service(ctx: &Context<'_>) -> async_graphql::Result<Arc<dyn RoxFeedApi>> {
    Ok(ctx.data::<Arc<dyn RoxFeedApi>>()?.clone())
}

/// Which page of which feed to read. All fields are optional: a request with
/// none reads the newest posts of the combined feed.
#[derive(InputObject, Default)]
pub struct FeedItemsFilter {
    /// `all` (the default), `rox` or `community`.
    pub feed: Option<String>,
    /// Only these categories; empty for every category.
    pub category_slugs: Option<Vec<String>>,
    /// Only posts the viewer saved, whatever feed they are shown in.
    pub bookmarked: Option<bool>,
    /// The last post of the previous page.
    pub after: Option<ID>,
}

/// Query resolver helper returning feed items.
pub async fn list_feed_items(
    ctx: &Context<'_>,
    source_type: Option<String>,
    category_slug: Option<String>,
    limit: Option<i32>,
    filter: Option<FeedItemsFilter>,
) -> async_graphql::Result<Vec<GraphqlFeedItem>> {
    let viewer_id = viewer_uuid(ctx)?;
    let filter = filter.unwrap_or_default();
    let query = FeedQuery {
        channel: filter
            .feed
            .as_deref()
            .map(parse_channel)
            .transpose()?
            .unwrap_or_default(),
        source_type: source_type.as_deref().map(parse_source_type).transpose()?,
        category_slugs: filter
            .category_slugs
            .into_iter()
            .flatten()
            .chain(category_slug)
            .collect(),
        bookmarked_only: filter.bookmarked.unwrap_or(false),
        after: filter
            .after
            .as_ref()
            .map(|id| parse_uuid(id, "feed item"))
            .transpose()?,
        limit: i64::from(limit.unwrap_or(50)),
    };
    let items = service(ctx)?.list_items(viewer_id, query).await?;
    Ok(items.into_iter().map(Into::into).collect())
}

/// Query resolver helper returning the categories in use.
pub async fn list_feed_categories(
    ctx: &Context<'_>,
) -> async_graphql::Result<Vec<GraphqlFeedCategory>> {
    viewer_uuid(ctx)?;
    let categories = service(ctx)?.list_categories().await?;
    Ok(categories.into_iter().map(Into::into).collect())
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
        let service = service(ctx)?;
        let author_name = service.signature(viewer(ctx)?).await?;
        let item = service.create_post(viewer_id, author_name, input).await?;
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

    /// Add the current user's reaction to a feed item, or take it back.
    async fn toggle_feed_reaction(
        &self,
        ctx: &Context<'_>,
        item_id: ID,
        emoji: String,
    ) -> async_graphql::Result<GraphqlFeedItem> {
        let viewer_id = viewer_uuid(ctx)?;
        let iid = parse_uuid(&item_id, "feed item")?;
        let item = service(ctx)?.toggle_reaction(viewer_id, iid, emoji).await?;
        Ok(item.into())
    }

    /// Count the current user once among those who opened a feed item, and
    /// return how many have.
    async fn record_feed_view(&self, ctx: &Context<'_>, item_id: ID) -> async_graphql::Result<i64> {
        let viewer_id = viewer_uuid(ctx)?;
        let iid = parse_uuid(&item_id, "feed item")?;
        service(ctx)?.record_view(viewer_id, iid).await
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
        let service = service(ctx)?;
        let author_name = service.signature(viewer(ctx)?).await?;
        let view = service
            .add_comment(viewer_id, iid, author_name, input.body, visibility)
            .await?;
        Ok(view.into())
    }
}

#[cfg(test)]
mod test;
