import type {
  FeedCommentView,
  FeedCommentVisibility,
  FeedItem,
  FeedSourceType,
} from './use-feed-store';

type GraphqlClientLike = {
  mutation: (
    query: string,
    variables: Record<string, unknown>
  ) => {
    toPromise: () => Promise<{
      data?: Record<string, unknown>;
      error?: unknown;
    }>;
  };
  query: (
    query: string,
    variables: Record<string, unknown>
  ) => {
    toPromise: () => Promise<{
      data?: Record<string, unknown>;
      error?: unknown;
    }>;
  };
};

const LIST_FEED_ITEMS_QUERY = `
  query RoxFeedItems($sourceType: String, $categorySlug: String, $limit: Int) {
    roxFeedItems(sourceType: $sourceType, categorySlug: $categorySlug, limit: $limit) {
      id
      sourceType
      sourceId
      sourceName
      domain
      categoryGroup
      categorySlug
      title
      summary
      url
      mediaUrl
      authorId
      authorName
      upvotes
      downvotes
      viewsCount
      createdAt
    }
  }
`;

const LIST_FEED_COMMENTS_QUERY = `
  query RoxFeedComments($itemId: ID!) {
    roxFeedComments(itemId: $itemId) {
      id
      itemId
      authorId
      authorName
      body
      visibility
      createdAt
      isOwnComment
    }
  }
`;

const VOTE_FEED_ITEM_MUTATION = `
  mutation VoteFeedItem($input: VoteFeedItemInput!) {
    voteFeedItem(input: $input) {
      id
      upvotes
      downvotes
    }
  }
`;

const TOGGLE_BOOKMARK_MUTATION = `
  mutation ToggleFeedBookmark($itemId: ID!) {
    toggleFeedBookmark(itemId: $itemId)
  }
`;

const CREATE_FEED_POST_MUTATION = `
  mutation CreateFeedPost($input: CreateFeedPostInput!) {
    createFeedPost(input: $input) {
      id
      sourceType
      sourceName
      domain
      categoryGroup
      categorySlug
      title
      summary
      url
      mediaUrl
      authorId
      authorName
      upvotes
      downvotes
      viewsCount
      createdAt
    }
  }
`;

const ADD_FEED_COMMENT_MUTATION = `
  mutation AddFeedComment($input: AddFeedCommentInput!) {
    addFeedComment(input: $input) {
      id
      itemId
      authorId
      authorName
      body
      visibility
      createdAt
      isOwnComment
    }
  }
`;

export function createRoxFeedApiClient(
  getClient: () => GraphqlClientLike | undefined
) {
  return {
    async listItems(params?: {
      sourceType?: FeedSourceType;
      categorySlug?: string;
      limit?: number;
    }): Promise<FeedItem[] | undefined> {
      const client = getClient();
      if (!client) return undefined;
      try {
        const result = await client
          .query(LIST_FEED_ITEMS_QUERY, {
            sourceType: params?.sourceType ?? null,
            categorySlug: params?.categorySlug ?? null,
            limit: params?.limit ?? 50,
          })
          .toPromise();
        if (result.error || !Array.isArray(result.data?.roxFeedItems)) {
          return undefined;
        }
        return (result.data.roxFeedItems as Record<string, unknown>[]).map(
          (row) => ({
            id: String(row.id ?? ''),
            sourceType: String(row.sourceType ?? 'curated') as FeedSourceType,
            sourceId: row.sourceId ? String(row.sourceId) : null,
            sourceName: String(row.sourceName ?? ''),
            domain: String(row.domain ?? 'rox.one'),
            categoryGroup: String(
              row.categoryGroup ?? 'topic'
            ) as FeedItem['categoryGroup'],
            categorySlug: String(row.categorySlug ?? 'ai'),
            title: String(row.title ?? ''),
            summary: String(row.summary ?? ''),
            url: row.url ? String(row.url) : null,
            mediaUrl: row.mediaUrl ? String(row.mediaUrl) : null,
            authorId: row.authorId ? String(row.authorId) : null,
            authorName: String(row.authorName ?? ''),
            upvotes: Number(row.upvotes ?? 0),
            downvotes: Number(row.downvotes ?? 0),
            likes: 0,
            viewsCount: Number(row.viewsCount ?? 0),
            reactions: {},
            createdAt: String(row.createdAt ?? new Date().toISOString()),
          })
        );
      } catch {
        return undefined;
      }
    },

    async listComments(itemId: string): Promise<FeedCommentView[] | undefined> {
      const client = getClient();
      if (!client) return undefined;
      try {
        const result = await client
          .query(LIST_FEED_COMMENTS_QUERY, { itemId })
          .toPromise();
        if (result.error || !Array.isArray(result.data?.roxFeedComments)) {
          return undefined;
        }
        return (result.data.roxFeedComments as Record<string, unknown>[]).map(
          (row) => ({
            id: String(row.id ?? ''),
            itemId: String(row.itemId ?? itemId),
            authorId: row.authorId ? String(row.authorId) : null,
            authorName: row.authorName ? String(row.authorName) : null,
            body: String(row.body ?? ''),
            visibility: String(
              row.visibility ?? 'public'
            ) as FeedCommentVisibility,
            createdAt: String(row.createdAt ?? new Date().toISOString()),
            isOwnComment: Boolean(row.isOwnComment),
          })
        );
      } catch {
        return undefined;
      }
    },

    async voteItem(itemId: string, direction: -1 | 0 | 1): Promise<boolean> {
      const client = getClient();
      if (!client) return false;
      try {
        const result = await client
          .mutation(VOTE_FEED_ITEM_MUTATION, {
            input: { itemId, direction },
          })
          .toPromise();
        return !result.error;
      } catch {
        return false;
      }
    },

    async toggleBookmark(itemId: string): Promise<boolean | undefined> {
      const client = getClient();
      if (!client) return undefined;
      try {
        const result = await client
          .mutation(TOGGLE_BOOKMARK_MUTATION, { itemId })
          .toPromise();
        if (result.error) return undefined;
        return Boolean(result.data?.toggleFeedBookmark);
      } catch {
        return undefined;
      }
    },

    async createPost(input: {
      sourceType: 'org' | 'user';
      sourceName: string;
      categoryGroup: string;
      categorySlug: string;
      title: string;
      summary: string;
      url?: string | null;
      mediaUrl?: string | null;
      authorName: string;
    }): Promise<boolean> {
      const client = getClient();
      if (!client) return false;
      try {
        const result = await client
          .mutation(CREATE_FEED_POST_MUTATION, {
            input: {
              sourceType: input.sourceType,
              sourceName: input.sourceName,
              categoryGroup: input.categoryGroup,
              categorySlug: input.categorySlug,
              title: input.title,
              summary: input.summary,
              url: input.url ?? null,
              mediaUrl: input.mediaUrl ?? null,
              authorName: input.authorName,
            },
          })
          .toPromise();
        return !result.error;
      } catch {
        return false;
      }
    },

    async addComment(input: {
      itemId: string;
      authorName: string;
      body: string;
      visibility: FeedCommentVisibility;
    }): Promise<FeedCommentView | undefined> {
      const client = getClient();
      if (!client) return undefined;
      try {
        const result = await client
          .mutation(ADD_FEED_COMMENT_MUTATION, { input })
          .toPromise();
        if (result.error || !result.data?.addFeedComment) return undefined;
        const row = result.data.addFeedComment as Record<string, unknown>;
        return {
          id: String(row.id ?? ''),
          itemId: String(row.itemId ?? input.itemId),
          authorId: row.authorId ? String(row.authorId) : null,
          authorName: row.authorName ? String(row.authorName) : null,
          body: String(row.body ?? input.body),
          visibility: String(
            row.visibility ?? input.visibility
          ) as FeedCommentVisibility,
          createdAt: String(row.createdAt ?? new Date().toISOString()),
          isOwnComment: Boolean(row.isOwnComment),
        };
      } catch {
        return undefined;
      }
    },
  };
}
