import { createQueryKeys } from '@lukemorales/query-key-factory';

/** Which posts a page of the feed holds. */
export type FeedPageScope = {
  feed: 'all' | 'rox' | 'community';
  /** Empty means every category. */
  categorySlugs: readonly string[];
  /** Posts the viewer saved, whatever feed they are in. */
  bookmarked: boolean;
};

export const roxFeedKeys = createQueryKeys('roxFeed', {
  page: (userId: string | undefined, scope: FeedPageScope) => [userId, scope],
  categories: null,
  comments: (userId: string | undefined, itemId: string) => [userId, itemId],
});
