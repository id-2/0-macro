import { usePending } from '@app/observability/flow';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type FeedPost,
  useFeedCategories,
  useFeedPages,
} from '@queries/rox-feed/rox-feed';
import { createMemo } from 'solid-js';
import { useFeed } from '../context/feed-context';

export type FeedPostsState =
  | { t: 'loading' }
  | { t: 'error' }
  | { t: 'ready'; posts: FeedPost[] };

/**
 * The posts of the tab the person is on. Every surface asks for the same
 * pages, so they are read once and a vote shows everywhere.
 */
export function createFeedPosts(saved: () => boolean) {
  const feed = useFeed();
  const query = useFeedPages(
    feed.userId,
    () => ({
      feed: saved() ? 'all' : feed.session().settings.tab,
      categorySlugs: saved() ? [] : [...feed.session().settings.categories],
      bookmarked: saved(),
    }),
    feed.api
  );
  const state = createMemo((): FeedPostsState => {
    if (query.isPending) return { t: 'loading' };
    // Posts already read stay on screen when a later read fails.
    const data = query.data;
    if (!data) return { t: 'error' };
    return { t: 'ready', posts: data.pages.flat() };
  });
  usePending('feed.posts', () => state().t === 'loading');

  return {
    state,
    /** A later read failed: what is shown may be out of date. */
    isStale: () => query.isError && state().t === 'ready',
    hasMore: () => query.hasNextPage,
    isLoadingMore: () => query.isFetchingNextPage,
    loadMore: () => fireAndForget(query.fetchNextPage(), 'feed.more'),
    retry: () => fireAndForget(query.refetch(), 'feed.retry'),
  };
}

/** Categories by the names the editors gave them; empty until they load. */
export function createFeedCategories() {
  const query = useFeedCategories(useFeed().api);
  return {
    list: () => (query.isPending ? [] : (query.data ?? [])),
    isPending: () => query.isPending,
    failed: () => query.isError && !query.data,
    retry: () => fireAndForget(query.refetch(), 'feed.categories'),
  };
}
