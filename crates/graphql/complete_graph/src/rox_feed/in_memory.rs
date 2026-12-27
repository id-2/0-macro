//! In-memory [`RoxFeedApi`] for unit and ACL schema tests.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use rox_feed::{
    FeedChannel, FeedComment, FeedCommentView, FeedCommentVisibility, FeedItem, FeedSourceType,
    apply_vote, parse_reaction, sanitize_comment_for_viewer,
    view::{FeedCategory, FeedItemView, FeedQuery, FeedReactionCount},
};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::{
    CreateFeedPostInput, RoxFeedApi, fallback_signature, item_not_found, map_feed_error,
    new_comment, new_post,
};

/// In-memory [`RoxFeedApi`] implementation for unit and ACL schema tests.
#[derive(Default)]
pub struct InMemoryRoxFeedService {
    /// Stored feed items.
    items: Mutex<Vec<FeedItem>>,
    /// Stored votes keyed by `(item_id, user_id)`.
    votes: Mutex<HashMap<(Uuid, Uuid), i8>>,
    /// Stored bookmarks keyed by `(item_id, user_id)`.
    bookmarks: Mutex<HashSet<(Uuid, Uuid)>>,
    /// Stored reactions as `(item_id, user_id, emoji)`.
    reactions: Mutex<HashSet<(Uuid, Uuid, &'static str)>>,
    /// Who has opened which post, as `(item_id, user_id)`.
    views: Mutex<HashSet<(Uuid, Uuid)>>,
    /// Stored comments.
    comments: Mutex<Vec<FeedComment>>,
}

impl InMemoryRoxFeedService {
    /// A post `viewer_id` may see.
    fn visible_item(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<FeedItem> {
        self.items
            .lock()
            .expect("items lock")
            .iter()
            .find(|i| i.id == item_id && i.visible_to(viewer_id))
            .cloned()
            .ok_or_else(item_not_found)
    }

    /// The post with what `viewer_id` did with it.
    fn view(&self, viewer_id: Uuid, item: FeedItem) -> FeedItemView {
        let key = (item.id, viewer_id);
        let reactions = self.reactions.lock().expect("reactions lock");
        let comments = self.comments.lock().expect("comments lock");
        let is_author = item.author_id == Some(viewer_id);
        FeedItemView {
            source: None,
            viewer_vote: *self
                .votes
                .lock()
                .expect("votes lock")
                .get(&key)
                .unwrap_or(&0),
            viewer_bookmarked: self
                .bookmarks
                .lock()
                .expect("bookmarks lock")
                .contains(&key),
            comments_count: comments
                .iter()
                .filter(|c| c.item_id == item.id)
                .filter_map(|c| sanitize_comment_for_viewer(c, viewer_id, is_author))
                .count() as i64,
            reactions: rox_feed::REACTIONS
                .into_iter()
                .filter_map(|emoji| {
                    let count = reactions
                        .iter()
                        .filter(|(id, _, left)| *id == item.id && *left == emoji)
                        .count() as i64;
                    (count > 0).then(|| FeedReactionCount {
                        emoji: emoji.to_owned(),
                        count,
                        mine: reactions.contains(&(item.id, viewer_id, emoji)),
                    })
                })
                .collect(),
            item,
        }
    }
}

#[async_graphql::async_trait::async_trait]
impl RoxFeedApi for InMemoryRoxFeedService {
    async fn list_items(
        &self,
        viewer_id: Uuid,
        query: FeedQuery,
    ) -> async_graphql::Result<Vec<FeedItemView>> {
        let mut items: Vec<FeedItem> = self
            .items
            .lock()
            .expect("items lock")
            .iter()
            .filter(|i| i.visible_to(viewer_id))
            .filter(|i| match query.channel {
                FeedChannel::All => true,
                FeedChannel::Rox => i.source_type == FeedSourceType::Curated,
                FeedChannel::Community => i.source_type != FeedSourceType::Curated,
            })
            .filter(|i| query.source_type.is_none_or(|st| i.source_type == st))
            .filter(|i| {
                query.category_slugs.is_empty() || query.category_slugs.contains(&i.category_slug)
            })
            .cloned()
            .collect();
        items.sort_by_key(|i| std::cmp::Reverse((i.published_at, i.id)));
        Ok(items
            .into_iter()
            .map(|item| self.view(viewer_id, item))
            .filter(|view| !query.bookmarked_only || view.viewer_bookmarked)
            .take(query.limit.clamp(1, 100) as usize)
            .collect())
    }

    async fn list_categories(&self) -> async_graphql::Result<Vec<FeedCategory>> {
        Ok(Vec::new())
    }

    async fn signature(&self, viewer: &RoxUserIdStr<'static>) -> async_graphql::Result<String> {
        Ok(fallback_signature(viewer))
    }

    async fn create_post(
        &self,
        viewer_id: Uuid,
        author_name: String,
        input: CreateFeedPostInput,
    ) -> async_graphql::Result<FeedItemView> {
        let item = new_post(viewer_id, author_name, input)?;
        self.items.lock().expect("items lock").push(item.clone());
        Ok(self.view(viewer_id, item))
    }

    async fn vote_item(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        direction: i8,
    ) -> async_graphql::Result<FeedItemView> {
        let updated = {
            let mut items = self.items.lock().expect("items lock");
            let item = items
                .iter_mut()
                .find(|i| i.id == item_id && i.visible_to(viewer_id))
                .ok_or_else(item_not_found)?;
            let mut votes = self.votes.lock().expect("votes lock");
            let previous = votes.get(&(item_id, viewer_id)).copied();
            let next = apply_vote(&mut item.upvotes, &mut item.downvotes, previous, direction)
                .map_err(map_feed_error)?;
            match next {
                Some(direction) => votes.insert((item_id, viewer_id), direction),
                None => votes.remove(&(item_id, viewer_id)),
            };
            item.clone()
        };
        Ok(self.view(viewer_id, updated))
    }

    async fn toggle_reaction(
        &self,
        viewer_id: Uuid,
        item_id: Uuid,
        emoji: String,
    ) -> async_graphql::Result<FeedItemView> {
        let emoji = parse_reaction(&emoji).map_err(map_feed_error)?;
        let item = self.visible_item(viewer_id, item_id)?;
        {
            let mut reactions = self.reactions.lock().expect("reactions lock");
            let key = (item_id, viewer_id, emoji);
            if !reactions.remove(&key) {
                reactions.insert(key);
            }
        }
        Ok(self.view(viewer_id, item))
    }

    async fn record_view(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<i64> {
        let mut items = self.items.lock().expect("items lock");
        let item = items
            .iter_mut()
            .find(|i| i.id == item_id && i.visible_to(viewer_id))
            .ok_or_else(item_not_found)?;
        if self
            .views
            .lock()
            .expect("views lock")
            .insert((item_id, viewer_id))
        {
            item.views_count += 1;
        }
        Ok(item.views_count)
    }

    async fn toggle_bookmark(&self, viewer_id: Uuid, item_id: Uuid) -> async_graphql::Result<bool> {
        self.visible_item(viewer_id, item_id)?;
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
        let comment = new_comment(viewer_id, item_id, author_name, &body, visibility)?;
        self.visible_item(viewer_id, item_id)?;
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
        let author_id = self.visible_item(viewer_id, item_id)?.author_id;
        let is_author = is_post_author_or_org_admin || author_id == Some(viewer_id);

        let guard = self.comments.lock().expect("comments lock");
        Ok(guard
            .iter()
            .filter(|c| c.item_id == item_id)
            .filter_map(|c| sanitize_comment_for_viewer(c, viewer_id, is_author))
            .collect())
    }
}
