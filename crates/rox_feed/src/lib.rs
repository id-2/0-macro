use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;
use url::Url;
use uuid::Uuid;

pub mod view;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FeedError {
    #[error("invalid vote direction: {0}; expected -1, 0, or 1")]
    InvalidVoteDirection(i8),
    #[error("comment body cannot be empty")]
    EmptyCommentBody,
    #[error("curated posts cannot be published by users")]
    CuratedNotPublishable,
    #[error("link must be an http or https URL")]
    InvalidLink,
    #[error("title must have 1 to {MAX_TITLE_CHARS} characters")]
    InvalidTitle,
    #[error("text must have at most {MAX_BODY_CHARS} characters")]
    BodyTooLong,
    #[error("unsupported reaction")]
    UnsupportedReaction,
}

/// Longest headline of a post, in characters.
pub const MAX_TITLE_CHARS: usize = 300;
/// Longest text of a post or a comment, in characters.
pub const MAX_BODY_CHARS: usize = 5_000;
/// The reactions a post accepts.
pub const REACTIONS: [&str; 6] = ["❤️", "🔥", "💡", "👍", "🎯", "🚀"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedSourceType {
    Curated,
    Org,
    User,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedCommentVisibility {
    Public,
    PrivateNamed,
    PrivateAnon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedSubscriptionKind {
    Category,
    Org,
    User,
}

/// Where a post is in its editorial life. Only a published post reaches
/// readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedItemStatus {
    Draft,
    Published,
    Unpublished,
    Archived,
}

impl FeedItemStatus {
    /// The persisted and serialized key.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Published => "published",
            Self::Unpublished => "unpublished",
            Self::Archived => "archived",
        }
    }

    /// Reads the persisted key.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        [
            Self::Draft,
            Self::Published,
            Self::Unpublished,
            Self::Archived,
        ]
        .into_iter()
        .find(|status| status.as_str() == raw)
    }

    /// Whether an editor may move a post from this status to `next`.
    ///
    /// A post readers have seen never becomes a draft again, and an archived
    /// one returns through `Unpublished`, so that restoring it does not put it
    /// in front of readers by itself.
    #[must_use]
    pub fn may_become(self, next: Self) -> bool {
        match self {
            Self::Draft => matches!(next, Self::Published | Self::Archived),
            Self::Published => matches!(next, Self::Unpublished | Self::Archived),
            Self::Unpublished => matches!(next, Self::Published | Self::Archived),
            Self::Archived => next == Self::Unpublished,
        }
    }
}

/// One of the feeds a reader can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FeedChannel {
    /// Rox and the community together.
    #[default]
    All,
    /// Posts by Rox's editors.
    Rox,
    /// Posts by people.
    Community,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedItem {
    pub id: Uuid,
    pub source_type: FeedSourceType,
    pub source_id: Option<Uuid>,
    pub source_name: String,
    pub domain: String,
    pub category_group: String,
    pub category_slug: String,
    pub title: String,
    pub summary: String,
    pub url: Option<String>,
    pub media_url: Option<String>,
    pub author_id: Option<Uuid>,
    pub author_name: String,
    pub upvotes: i64,
    pub downvotes: i64,
    pub views_count: i64,
    pub created_at: DateTime<Utc>,
    pub published_at: DateTime<Utc>,
    pub status: FeedItemStatus,
}

impl FeedItem {
    #[must_use]
    pub fn score(&self) -> i64 {
        self.upvotes - self.downvotes
    }

    /// Whether `viewer_id` may see this post, and so vote, bookmark or comment.
    ///
    /// A draft, withdrawn or archived post is hidden from everybody, its author
    /// included: only the owner's editing screen shows it.
    ///
    /// A post stores its author but not the organization it was written for, so
    /// an `Org` post stays with its author: nothing here can tell who else
    /// belongs to that organization.
    #[must_use]
    pub fn visible_to(&self, viewer_id: Uuid) -> bool {
        self.status == FeedItemStatus::Published
            && (self.source_type != FeedSourceType::Org || self.author_id == Some(viewer_id))
    }
}

impl FeedSourceType {
    /// Refuses the source types only the editorial pipeline may write.
    pub fn ensure_publishable(self) -> Result<(), FeedError> {
        match self {
            Self::Curated => Err(FeedError::CuratedNotPublishable),
            Self::Org | Self::User => Ok(()),
        }
    }
}

/// Parses a link a person attached to a post, allowing only web addresses.
pub fn parse_feed_link(raw: &str) -> Result<Url, FeedError> {
    let link = Url::parse(raw).map_err(|_| FeedError::InvalidLink)?;
    if matches!(link.scheme(), "http" | "https") {
        Ok(link)
    } else {
        Err(FeedError::InvalidLink)
    }
}

/// Trims a headline and refuses an empty or overlong one.
pub fn parse_feed_title(raw: &str) -> Result<String, FeedError> {
    let title = raw.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(FeedError::InvalidTitle);
    }
    Ok(title.to_owned())
}

/// Trims the text of a post, which may be empty, and refuses an overlong one.
pub fn parse_feed_body(raw: &str) -> Result<String, FeedError> {
    let body = raw.trim();
    if body.chars().count() > MAX_BODY_CHARS {
        return Err(FeedError::BodyTooLong);
    }
    Ok(body.to_owned())
}

/// Accepts one of [`REACTIONS`].
pub fn parse_reaction(raw: &str) -> Result<&'static str, FeedError> {
    REACTIONS
        .into_iter()
        .find(|reaction| *reaction == raw)
        .ok_or(FeedError::UnsupportedReaction)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedComment {
    pub id: Uuid,
    pub item_id: Uuid,
    pub author_id: Uuid,
    pub author_name: String,
    pub body: String,
    pub visibility: FeedCommentVisibility,
    pub created_at: DateTime<Utc>,
}

/// Sanitized comment representation safe to send to a specific viewer.
///
/// For `FeedCommentVisibility::PrivateAnon`, `author_id` and `author_name` are
/// always `None` — even when the viewer is the post author or an org admin —
/// so anonymous identity is never leaked over the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedCommentView {
    pub id: Uuid,
    pub item_id: Uuid,
    pub author_id: Option<Uuid>,
    pub author_name: Option<String>,
    pub body: String,
    pub visibility: FeedCommentVisibility,
    pub created_at: DateTime<Utc>,
    pub is_own_comment: bool,
}

/// Strict server-side privacy ACL for comments.
///
/// - `Public`: visible to everyone, preserves `author_id` and `author_name`.
/// - `PrivateNamed`: visible only to the comment author or post author / org admin,
///   preserves `author_id` and `author_name`.
/// - `PrivateAnon`: visible only to the comment author or post author / org admin,
///   **strips** `author_id = None` and `author_name = None` (even for org admins!)
///   so identity is never leaked.
#[must_use]
pub fn sanitize_comment_for_viewer(
    comment: &FeedComment,
    viewer_id: Uuid,
    is_post_author_or_org_admin: bool,
) -> Option<FeedCommentView> {
    let is_own_comment = comment.author_id == viewer_id;

    match comment.visibility {
        FeedCommentVisibility::Public => Some(FeedCommentView {
            id: comment.id,
            item_id: comment.item_id,
            author_id: Some(comment.author_id),
            author_name: Some(comment.author_name.clone()),
            body: comment.body.clone(),
            visibility: comment.visibility,
            created_at: comment.created_at,
            is_own_comment,
        }),
        FeedCommentVisibility::PrivateNamed => {
            if !is_own_comment && !is_post_author_or_org_admin {
                return None;
            }
            Some(FeedCommentView {
                id: comment.id,
                item_id: comment.item_id,
                author_id: Some(comment.author_id),
                author_name: Some(comment.author_name.clone()),
                body: comment.body.clone(),
                visibility: comment.visibility,
                created_at: comment.created_at,
                is_own_comment,
            })
        }
        FeedCommentVisibility::PrivateAnon => {
            if !is_own_comment && !is_post_author_or_org_admin {
                return None;
            }
            Some(FeedCommentView {
                id: comment.id,
                item_id: comment.item_id,
                author_id: None,
                author_name: None,
                body: comment.body.clone(),
                visibility: comment.visibility,
                created_at: comment.created_at,
                is_own_comment,
            })
        }
    }
}

/// Applies a Reddit-style vote transition (`-1`, `0`, or `1`) for a single user.
///
/// Clicking the same active direction toggles the vote off (returns `None`).
/// Switching between `-1` and `1` updates counters atomically without double-counting.
/// Passing `0` clears any existing vote.
pub fn apply_vote(
    upvotes: &mut i64,
    downvotes: &mut i64,
    previous: Option<i8>,
    requested: i8,
) -> Result<Option<i8>, FeedError> {
    if !matches!(requested, -1 | 0 | 1) {
        return Err(FeedError::InvalidVoteDirection(requested));
    }

    let next = if requested == 0 || previous == Some(requested) {
        None
    } else {
        Some(requested)
    };

    if let Some(prev) = previous {
        match prev {
            1 => *upvotes = (*upvotes - 1).max(0),
            -1 => *downvotes = (*downvotes - 1).max(0),
            _ => {}
        }
    }

    if let Some(n) = next {
        match n {
            1 => *upvotes += 1,
            -1 => *downvotes += 1,
            _ => {}
        }
    }

    Ok(next)
}

/// Filters items by subscribed category slugs.
///
/// When `subscribed_slugs` is empty, all items are returned.
#[must_use]
pub fn filter_items_by_categories<'a>(
    items: &'a [FeedItem],
    subscribed_slugs: &HashSet<String>,
) -> Vec<&'a FeedItem> {
    if subscribed_slugs.is_empty() {
        return items.iter().collect();
    }
    items
        .iter()
        .filter(|item| subscribed_slugs.contains(&item.category_slug))
        .collect()
}

/// Filters items by source tab (`curated` vs `community`, which combines `org` and `user`).
#[must_use]
pub fn filter_items_by_source<'a>(items: &'a [FeedItem], curated_only: bool) -> Vec<&'a FeedItem> {
    items
        .iter()
        .filter(|item| {
            if curated_only {
                item.source_type == FeedSourceType::Curated
            } else {
                matches!(item.source_type, FeedSourceType::Org | FeedSourceType::User)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_comment(author_id: Uuid, visibility: FeedCommentVisibility) -> FeedComment {
        FeedComment {
            id: Uuid::new_v4(),
            item_id: Uuid::new_v4(),
            author_id,
            author_name: "Elena Vance".to_string(),
            body: "Important feedback about this rollout.".to_string(),
            visibility,
            created_at: Utc::now(),
        }
    }

    fn sample_item(source_type: FeedSourceType, category_slug: &str) -> FeedItem {
        FeedItem {
            id: Uuid::new_v4(),
            source_type,
            source_id: None,
            source_name: "Rox Editorial".to_string(),
            domain: "rox.one".to_string(),
            category_group: "Topic".to_string(),
            category_slug: category_slug.to_string(),
            title: "Sample".to_string(),
            summary: "Summary".to_string(),
            url: None,
            media_url: None,
            author_id: None,
            author_name: "Rox".to_string(),
            upvotes: 10,
            downvotes: 2,
            views_count: 100,
            created_at: Utc::now(),
            published_at: Utc::now(),
            status: FeedItemStatus::Published,
        }
    }

    #[test]
    fn only_published_posts_reach_readers() {
        let author = Uuid::now_v7();
        for status in [
            FeedItemStatus::Draft,
            FeedItemStatus::Unpublished,
            FeedItemStatus::Archived,
        ] {
            let mut item = sample_item(FeedSourceType::Curated, "ai");
            item.author_id = Some(author);
            item.status = status;
            assert!(!item.visible_to(author), "{status:?}");
            assert_eq!(FeedItemStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(FeedItemStatus::parse("deleted"), None);
    }

    #[test]
    fn archived_posts_return_unpublished_and_seen_posts_never_become_drafts() {
        use FeedItemStatus::{Archived, Draft, Published, Unpublished};
        for (from, to) in [
            (Draft, Published),
            (Published, Unpublished),
            (Unpublished, Published),
            (Published, Archived),
            (Archived, Unpublished),
        ] {
            assert!(from.may_become(to), "{from:?} to {to:?}");
        }
        for (from, to) in [
            (Archived, Published),
            (Published, Draft),
            (Unpublished, Draft),
            (Published, Published),
        ] {
            assert!(!from.may_become(to), "{from:?} to {to:?}");
        }
    }

    #[test]
    fn text_is_trimmed_and_bounded() {
        assert_eq!(parse_feed_title("  Title "), Ok("Title".to_owned()));
        assert_eq!(parse_feed_title("  "), Err(FeedError::InvalidTitle));
        // Counted in characters: Cyrillic takes two bytes each.
        assert!(parse_feed_title(&"я".repeat(MAX_TITLE_CHARS)).is_ok());
        assert_eq!(
            parse_feed_title(&"я".repeat(MAX_TITLE_CHARS + 1)),
            Err(FeedError::InvalidTitle)
        );
        assert_eq!(parse_feed_body(""), Ok(String::new()));
        assert_eq!(
            parse_feed_body(&"я".repeat(MAX_BODY_CHARS + 1)),
            Err(FeedError::BodyTooLong)
        );
        assert_eq!(parse_reaction("🔥"), Ok("🔥"));
        assert_eq!(parse_reaction("x"), Err(FeedError::UnsupportedReaction));
    }

    #[test]
    fn org_posts_are_visible_only_to_their_author() {
        let author = Uuid::now_v7();
        let stranger = Uuid::now_v7();
        for (source, seen_by_stranger) in [
            (FeedSourceType::Curated, true),
            (FeedSourceType::User, true),
            (FeedSourceType::Org, false),
        ] {
            let mut item = sample_item(source, "ai");
            item.author_id = Some(author);
            assert!(item.visible_to(author));
            assert_eq!(item.visible_to(stranger), seen_by_stranger, "{source:?}");
        }
        assert!(!sample_item(FeedSourceType::Org, "ai").visible_to(stranger));
    }

    #[test]
    fn only_web_links_are_accepted() {
        assert!(parse_feed_link("https://example.com/a").is_ok());
        assert!(parse_feed_link("http://example.com").is_ok());
        for raw in [
            "javascript:alert(1)",
            " JaVaScRiPt:alert(1)",
            "java\nscript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
            "/relative",
            "",
        ] {
            assert_eq!(parse_feed_link(raw), Err(FeedError::InvalidLink), "{raw:?}");
        }
    }

    #[test]
    fn public_comment_visible_to_everyone_with_identity() {
        let author_id = Uuid::new_v4();
        let stranger_id = Uuid::new_v4();
        let comment = sample_comment(author_id, FeedCommentVisibility::Public);

        let view = sanitize_comment_for_viewer(&comment, stranger_id, false)
            .expect("public comment must be visible");
        assert_eq!(view.author_id, Some(author_id));
        assert_eq!(view.author_name.as_deref(), Some("Elena Vance"));
        assert!(!view.is_own_comment);
    }

    #[test]
    fn private_named_hidden_from_strangers_visible_to_author_and_admin() {
        let author_id = Uuid::new_v4();
        let admin_id = Uuid::new_v4();
        let stranger_id = Uuid::new_v4();
        let comment = sample_comment(author_id, FeedCommentVisibility::PrivateNamed);

        assert!(sanitize_comment_for_viewer(&comment, stranger_id, false).is_none());

        let author_view = sanitize_comment_for_viewer(&comment, author_id, false)
            .expect("author must see own private_named comment");
        assert_eq!(author_view.author_id, Some(author_id));
        assert_eq!(author_view.author_name.as_deref(), Some("Elena Vance"));
        assert!(author_view.is_own_comment);

        let admin_view = sanitize_comment_for_viewer(&comment, admin_id, true)
            .expect("admin must see private_named comment");
        assert_eq!(admin_view.author_id, Some(author_id));
        assert_eq!(admin_view.author_name.as_deref(), Some("Elena Vance"));
        assert!(!admin_view.is_own_comment);
    }

    #[test]
    fn private_anon_strips_identity_even_for_admin_and_author_view() {
        let author_id = Uuid::new_v4();
        let admin_id = Uuid::new_v4();
        let stranger_id = Uuid::new_v4();
        let comment = sample_comment(author_id, FeedCommentVisibility::PrivateAnon);

        assert!(sanitize_comment_for_viewer(&comment, stranger_id, false).is_none());

        let admin_view = sanitize_comment_for_viewer(&comment, admin_id, true)
            .expect("admin must see private_anon body");
        assert_eq!(
            admin_view.author_id, None,
            "admin must NOT receive author_id"
        );
        assert_eq!(
            admin_view.author_name, None,
            "admin must NOT receive author_name"
        );
        assert!(!admin_view.is_own_comment);

        let author_view = sanitize_comment_for_viewer(&comment, author_id, false)
            .expect("author must see own private_anon comment");
        assert_eq!(author_view.author_id, None);
        assert_eq!(author_view.author_name, None);
        assert!(author_view.is_own_comment);
    }

    #[test]
    fn apply_vote_deduplicates_toggles_and_switches() {
        let mut up = 5;
        let mut down = 1;

        let state = apply_vote(&mut up, &mut down, None, 1).unwrap();
        assert_eq!((state, up, down), (Some(1), 6, 1));

        // Clicking upvote again toggles it off.
        let state = apply_vote(&mut up, &mut down, state, 1).unwrap();
        assert_eq!((state, up, down), (None, 5, 1));

        // Upvote then switch directly to downvote.
        let state = apply_vote(&mut up, &mut down, state, 1).unwrap();
        assert_eq!((state, up, down), (Some(1), 6, 1));
        let state = apply_vote(&mut up, &mut down, state, -1).unwrap();
        assert_eq!((state, up, down), (Some(-1), 5, 2));

        // Clear explicitly with 0.
        let state = apply_vote(&mut up, &mut down, state, 0).unwrap();
        assert_eq!((state, up, down), (None, 5, 1));

        // Reject invalid direction.
        assert_eq!(
            apply_vote(&mut up, &mut down, None, 2),
            Err(FeedError::InvalidVoteDirection(2))
        );
    }

    #[test]
    fn filter_by_categories_and_source() {
        let items = vec![
            sample_item(FeedSourceType::Curated, "ai"),
            sample_item(FeedSourceType::Org, "engineering"),
            sample_item(FeedSourceType::User, "ai"),
        ];

        assert_eq!(filter_items_by_source(&items, true).len(), 1);
        assert_eq!(filter_items_by_source(&items, false).len(), 2);

        let mut slugs = HashSet::new();
        assert_eq!(filter_items_by_categories(&items, &slugs).len(), 3);

        slugs.insert("ai".to_string());
        assert_eq!(filter_items_by_categories(&items, &slugs).len(), 2);
    }
}
