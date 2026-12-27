import type { TypedDocumentNode } from '@graphql-typed-document-node/core';
import type { AnyVariables } from '@urql/core';
import {
  type AddFeedCommentInput,
  AddFeedPostCommentDocument,
  CreateFeedPostDocument,
  type CreateFeedPostInput,
  type FeedCommentFieldsFragment,
  type FeedItemsFilter,
  type FeedPostFieldsFragment,
  RecordFeedPostViewDocument,
  RoxFeedCategoriesDocument,
  type RoxFeedCategoriesQuery,
  RoxFeedCommentsDocument,
  RoxFeedPageDocument,
  ToggleFeedPostBookmarkDocument,
  ToggleFeedPostReactionDocument,
  VoteFeedPostDocument,
} from './graphql/generated/graphql';
import { getGraphqlSoupNetworkClient } from './graphql-soup';

export type FeedPost = FeedPostFieldsFragment;
export type FeedComment = FeedCommentFieldsFragment;
export type FeedCategory = RoxFeedCategoriesQuery['roxFeedCategories'][number];
export type { AddFeedCommentInput, CreateFeedPostInput, FeedItemsFilter };

async function read<Data, Variables extends AnyVariables>(
  document: TypedDocumentNode<Data, Variables>,
  variables: Variables,
  signal?: AbortSignal
): Promise<Data> {
  const result = await getGraphqlSoupNetworkClient()
    .query(document, variables, {
      requestPolicy: 'network-only',
      fetchOptions: { signal },
    })
    .toPromise();
  signal?.throwIfAborted();
  if (result.error) throw result.error;
  if (!result.data) throw new Error('Feed read returned no data');
  return result.data;
}

async function write<Data, Variables extends AnyVariables>(
  document: TypedDocumentNode<Data, Variables>,
  variables: Variables
): Promise<Data> {
  const result = await getGraphqlSoupNetworkClient()
    .mutation(document, variables)
    .toPromise();
  if (result.error) throw result.error;
  if (!result.data) throw new Error('Feed write returned no data');
  return result.data;
}

/** The news feed's server calls; each throws when the server refuses. */
export const roxFeedApi = {
  page: async (
    limit: number,
    filter: FeedItemsFilter,
    signal?: AbortSignal
  ): Promise<FeedPost[]> =>
    (await read(RoxFeedPageDocument, { limit, filter }, signal)).roxFeedItems,
  categories: async (signal?: AbortSignal): Promise<FeedCategory[]> =>
    (await read(RoxFeedCategoriesDocument, {}, signal)).roxFeedCategories,
  comments: async (
    itemId: string,
    signal?: AbortSignal
  ): Promise<FeedComment[]> =>
    (await read(RoxFeedCommentsDocument, { itemId }, signal)).roxFeedComments,
  vote: async (itemId: string, direction: -1 | 0 | 1): Promise<FeedPost> =>
    (await write(VoteFeedPostDocument, { input: { itemId, direction } }))
      .voteFeedItem,
  toggleReaction: async (itemId: string, emoji: string): Promise<FeedPost> =>
    (await write(ToggleFeedPostReactionDocument, { itemId, emoji }))
      .toggleFeedReaction,
  toggleBookmark: async (itemId: string): Promise<boolean> =>
    (await write(ToggleFeedPostBookmarkDocument, { itemId }))
      .toggleFeedBookmark,
  recordView: async (itemId: string): Promise<number> =>
    (await write(RecordFeedPostViewDocument, { itemId })).recordFeedView,
  createPost: async (input: CreateFeedPostInput): Promise<FeedPost> =>
    (await write(CreateFeedPostDocument, { input })).createFeedPost,
  addComment: async (input: AddFeedCommentInput): Promise<FeedComment> =>
    (await write(AddFeedPostCommentDocument, { input })).addFeedComment,
};

export type RoxFeedApi = typeof roxFeedApi;
