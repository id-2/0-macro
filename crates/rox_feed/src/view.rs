//! What a reader asks for and gets: a page of a feed with their own votes,
//! bookmarks and reactions on it.

use uuid::Uuid;

use crate::{FeedChannel, FeedItem, FeedSourceType};

/// The editor-managed source of a curated post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedSource {
    /// `rox` for Rox's own editors, `external` for a publication Rox links to,
    /// `partner` for a partner.
    pub role: String,
    pub description: String,
    pub url: Option<String>,
}

/// How many people left one reaction, and whether the viewer is among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedReactionCount {
    pub emoji: String,
    pub count: i64,
    pub mine: bool,
}

/// A post as one viewer sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedItemView {
    pub item: FeedItem,
    pub source: Option<FeedSource>,
    /// `-1`, `0` or `1`.
    pub viewer_vote: i8,
    pub viewer_bookmarked: bool,
    /// Comments this viewer can read.
    pub comments_count: i64,
    pub reactions: Vec<FeedReactionCount>,
}

/// One page of a feed.
#[derive(Debug, Clone, Default)]
pub struct FeedQuery {
    pub channel: FeedChannel,
    pub source_type: Option<FeedSourceType>,
    /// Empty for every category.
    pub category_slugs: Vec<String>,
    pub bookmarked_only: bool,
    /// The last post of the previous page.
    pub after: Option<Uuid>,
    pub limit: i64,
}

/// A category posts are filed under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedCategory {
    pub slug: String,
    pub group: String,
    /// `None` for a built-in category the client translates itself.
    pub label_ru: Option<String>,
    pub label_en: Option<String>,
}
