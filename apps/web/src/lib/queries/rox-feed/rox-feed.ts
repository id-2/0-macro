import {
  type AddFeedCommentInput,
  type CreateFeedPostInput,
  type FeedComment,
  type FeedPost,
  type RoxFeedApi,
  roxFeedApi,
} from '@service-storage/graphql-rox-feed';
import {
  type InfiniteData,
  infiniteQueryOptions,
  keepPreviousData,
  queryOptions,
  useInfiniteQuery,
  useMutation,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { match } from 'ts-pattern';
import { queryClient } from '../client';
import { type FeedPageScope, roxFeedKeys } from './keys';
import {
  applyFeedPostAction,
  type FeedPostAction,
  undoFeedPostAction,
} from './optimistic';

export type {
  CreateFeedPostInput,
  FeedCategory,
  FeedComment,
  FeedPost,
  RoxFeedApi,
} from '@service-storage/graphql-rox-feed';
export type { FeedPageScope } from './keys';

export const FEED_PAGE_SIZE = 20;
const FRESH_MS = 60_000;

type FeedPages = InfiniteData<FeedPost[], string | undefined>;

function feedPageOptions(
  api: RoxFeedApi,
  userId: string | undefined,
  scope: FeedPageScope
) {
  return infiniteQueryOptions({
    queryKey: roxFeedKeys.page(userId, scope).queryKey,
    enabled: Boolean(userId),
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam, signal }) =>
      api.page(
        FEED_PAGE_SIZE,
        {
          feed: scope.feed,
          categorySlugs: [...scope.categorySlugs],
          bookmarked: scope.bookmarked,
          after: pageParam,
        },
        signal
      ),
    getNextPageParam: (page: FeedPost[]) =>
      page.length === FEED_PAGE_SIZE ? page.at(-1)?.id : undefined,
    staleTime: FRESH_MS,
    refetchOnWindowFocus: true,
    throwOnError: false,
  });
}

/** Posts of one feed, a page at a time. */
export function useFeedPages(
  userId: Accessor<string | undefined>,
  scope: Accessor<FeedPageScope>,
  api: RoxFeedApi = roxFeedApi
) {
  return useInfiniteQuery(() => feedPageOptions(api, userId(), scope()));
}

function feedCategoriesOptions(api: RoxFeedApi) {
  return queryOptions({
    queryKey: roxFeedKeys.categories.queryKey,
    queryFn: ({ signal }) => api.categories(signal),
    staleTime: 10 * FRESH_MS,
    placeholderData: keepPreviousData,
    throwOnError: false,
  });
}

/** Categories posts are filed under, with the editors' own names for them. */
export function useFeedCategories(api: RoxFeedApi = roxFeedApi) {
  return useQuery(() => feedCategoriesOptions(api));
}

function feedCommentsOptions(
  api: RoxFeedApi,
  userId: string | undefined,
  itemId: string
) {
  return queryOptions({
    queryKey: roxFeedKeys.comments(userId, itemId).queryKey,
    enabled: Boolean(userId),
    queryFn: ({ signal }) => api.comments(itemId, signal),
    throwOnError: false,
  });
}

/** Comments the viewer may read under one post. */
export function useFeedComments(
  userId: Accessor<string | undefined>,
  itemId: Accessor<string>,
  api: RoxFeedApi = roxFeedApi
) {
  return useQuery(() => feedCommentsOptions(api, userId(), itemId()));
}

/** Change one post in every loaded page that shows it. */
function patchPost(itemId: string, patch: (post: FeedPost) => FeedPost) {
  queryClient.setQueriesData<FeedPages>(
    { queryKey: roxFeedKeys.page._def },
    (data) =>
      data && {
        ...data,
        pages: data.pages.map((page) =>
          page.some((post) => post.id === itemId)
            ? page.map((post) => (post.id === itemId ? patch(post) : post))
            : page
        ),
      }
  );
}

function findPost(itemId: string): FeedPost | undefined {
  return queryClient
    .getQueriesData<FeedPages>({ queryKey: roxFeedKeys.page._def })
    .flatMap(([, data]) => data?.pages.flat() ?? [])
    .find((post) => post.id === itemId);
}

const POST_ACTION_KEY = ['roxFeed', 'postAction'];

/** Whether this is the only action on the post still waiting for the server. */
function isLastAction(itemId: string): boolean {
  return (
    queryClient.isMutating({
      mutationKey: POST_ACTION_KEY,
      predicate: (mutation) =>
        (mutation.state.variables as FeedPostAction | undefined)?.itemId ===
        itemId,
    }) <= 1
  );
}

function sendPostAction(
  api: RoxFeedApi,
  action: FeedPostAction
): Promise<Partial<FeedPost>> {
  return match(action)
    .returnType<Promise<Partial<FeedPost>>>()
    .with({ kind: 'vote' }, ({ itemId, direction }) =>
      api.vote(itemId, direction)
    )
    .with({ kind: 'reaction' }, ({ itemId, emoji }) =>
      api.toggleReaction(itemId, emoji)
    )
    .with({ kind: 'bookmark' }, async ({ itemId }) => ({
      viewerBookmarked: await api.toggleBookmark(itemId),
    }))
    .exhaustive((unknown: { kind?: unknown }) =>
      Promise.reject(new Error(`Unknown feed action: ${unknown.kind}`))
    );
}

/** Vote, react or save: shown at once, taken back when the server refuses. */
export function useFeedPostAction(api: RoxFeedApi = roxFeedApi) {
  return useMutation(() => ({
    mutationKey: POST_ACTION_KEY,
    mutationFn: (action: FeedPostAction) => sendPostAction(api, action),
    onMutate: async (action: FeedPostAction) => {
      // A read already on its way would bring back the state before this.
      await queryClient.cancelQueries({ queryKey: roxFeedKeys.page._def });
      const before = findPost(action.itemId);
      patchPost(action.itemId, (post) => applyFeedPostAction(post, action));
      return { undo: before && undoFeedPostAction(before, action) };
    },
    onSuccess: (confirmed, action) => {
      // An earlier answer does not know about the actions sent after it.
      if (isLastAction(action.itemId)) {
        patchPost(action.itemId, (post) => ({ ...post, ...confirmed }));
      }
      if (action.kind !== 'bookmark') return;
      // The open list keeps its rows; the saved list is read anew next time.
      return queryClient.invalidateQueries({
        queryKey: roxFeedKeys.page._def,
        predicate: (query) =>
          (query.queryKey.at(-1) as FeedPageScope | undefined)?.bookmarked ===
          true,
        refetchType: 'none',
      });
    },
    onError: (_error, action, context) => {
      const undo = context?.undo;
      if (undo) {
        patchPost(action.itemId, (post) => applyFeedPostAction(post, undo));
      }
    },
  }));
}

/** Count the viewer among those who opened a post. */
export async function recordFeedView(
  itemId: string,
  api: RoxFeedApi = roxFeedApi
): Promise<void> {
  const viewsCount = await api.recordView(itemId);
  patchPost(itemId, (post) => ({ ...post, viewsCount }));
}

export function useAddFeedComment(
  userId: Accessor<string | undefined>,
  api: RoxFeedApi = roxFeedApi
) {
  return useMutation(() => ({
    mutationFn: (input: AddFeedCommentInput) => api.addComment(input),
    onSuccess: (comment, input) => {
      const itemId = String(input.itemId);
      queryClient.setQueryData<FeedComment[]>(
        roxFeedKeys.comments(userId(), itemId).queryKey,
        (comments) => [...(comments ?? []), comment]
      );
      patchPost(itemId, (post) => ({
        ...post,
        commentsCount: post.commentsCount + 1,
      }));
    },
  }));
}

export function useCreateFeedPost(api: RoxFeedApi = roxFeedApi) {
  return useMutation(() => ({
    mutationFn: (input: CreateFeedPostInput) => api.createPost(input),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: roxFeedKeys.page._def }),
  }));
}
