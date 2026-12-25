use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;
use url::Url;
use uuid::Uuid;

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
}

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
}

impl FeedItem {
    #[must_use]
    pub fn score(&self) -> i64 {
        self.upvotes - self.downvotes
    }

    /// Whether `viewer_id` may see this post, and so vote, bookmark or comment.
    ///
    /// A post stores its author but not the organization it was written for, so
    /// an `Org` post stays with its author: nothing here can tell who else
    /// belongs to that organization.
    #[must_use]
    pub fn visible_to(&self, viewer_id: Uuid) -> bool {
        self.source_type != FeedSourceType::Org || self.author_id == Some(viewer_id)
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
        }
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
