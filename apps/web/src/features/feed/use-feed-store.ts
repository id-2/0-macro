import { usePreference } from '@app/preferences/use-preference';
import { getGraphqlSoupNetworkClient } from '@service-storage/graphql-soup';
import { createRoxFeedApiClient } from './feed-api';
import type { FeedCategoryGroupId } from './feed-categories';

function getFeedApi() {
  return createRoxFeedApiClient(() => {
    try {
      return getGraphqlSoupNetworkClient();
    } catch {
      return undefined;
    }
  });
}

export type FeedViewMode = 'rss' | 'cards';
export type FeedSourceFilter = 'curated' | 'community';
export type FeedSourceType = 'curated' | 'org' | 'user';
export type FeedCommentVisibility = 'public' | 'private_named' | 'private_anon';

export const FEED_COMMENT_PRIVACY_LABELS: Record<
  FeedCommentVisibility,
  string
> = {
  public: 'Публично · с именем',
  private_named: 'Приватно · с именем',
  private_anon: 'Приватно · анонимно',
};

export const FEED_REACTION_EMOJIS = ['🔥', '💡', '👍', '🎯', '🚀'] as const;

export type FeedComment = {
  id: string;
  itemId: string;
  authorId: string;
  authorName: string;
  body: string;
  visibility: FeedCommentVisibility;
  createdAt: string;
};

export type FeedCommentView = {
  id: string;
  itemId: string;
  authorId: string | null;
  authorName: string | null;
  body: string;
  visibility: FeedCommentVisibility;
  createdAt: string;
  isOwnComment: boolean;
};

export type FeedItem = {
  id: string;
  sourceType: FeedSourceType;
  sourceId: string | null;
  sourceName: string;
  domain: string;
  categoryGroup: FeedCategoryGroupId;
  categorySlug: string;
  title: string;
  summary: string;
  url: string | null;
  mediaUrl: string | null;
  authorId: string | null;
  authorName: string;
  upvotes: number;
  downvotes: number;
  likes: number;
  viewsCount: number;
  reactions: Record<string, number>;
  createdAt: string;
};

export type FeedStoreState = {
  showOnHome: boolean;
  viewMode: FeedViewMode;
  source: FeedSourceFilter;
  subscribedCategories: string[];
  subscribedOrgs: string[];
  subscribedUsers: string[];
  items: FeedItem[];
  comments: FeedComment[];
  votesByItem: Record<string, -1 | 1>;
  likesByItem: Record<string, boolean>;
  reactionsByItem: Record<string, string[]>;
  bookmarks: string[];
};

export const FEED_PREFERENCE_KEY = 'macro:rox-feed:v1';

export const SEEDED_FEED_ITEMS: FeedItem[] = [
  {
    id: 'curated-1',
    sourceType: 'curated',
    sourceId: null,
    sourceName: 'Rox Editorial',
    domain: 'blog.rox.one',
    categoryGroup: 'topic',
    categorySlug: 'ai',
    title: 'Multi-agent workspaces: designing quiet coordination loops',
    summary:
      'How teams keep human attention on high-leverage decisions while background agents handle synthesis, triage, and draft preparation.',
    url: 'https://blog.rox.one/multi-agent-workspaces',
    mediaUrl: null,
    authorId: null,
    authorName: 'Rox Editorial',
    upvotes: 142,
    downvotes: 6,
    likes: 89,
    viewsCount: 2410,
    reactions: { '🔥': 34, '💡': 28, '🚀': 19 },
    createdAt: '2026-12-21T08:15:00Z',
  },
  {
    id: 'curated-2',
    sourceType: 'curated',
    sourceId: null,
    sourceName: 'Systems Weekly',
    domain: 'systemsweekly.dev',
    categoryGroup: 'topic',
    categorySlug: 'devtools',
    title: 'Zero-copy local caches in browser WASM runtimes',
    summary:
      'A practical look at SQLite-compatible storage engines in the browser and how deferred transactions cut cold-start latency.',
    url: 'https://systemsweekly.dev/wasm-zero-copy',
    mediaUrl:
      'https://images.unsplash.com/photo-1555066931-4365d14bab8c?auto=format&fit=crop&w=960&q=80',
    authorId: null,
    authorName: 'M. Lindqvist',
    upvotes: 98,
    downvotes: 3,
    likes: 54,
    viewsCount: 1640,
    reactions: { '💡': 22, '🎯': 15 },
    createdAt: '2026-12-21T06:40:00Z',
  },
  {
    id: 'curated-3',
    sourceType: 'curated',
    sourceId: null,
    sourceName: 'Product Craft',
    domain: 'productcraft.io',
    categoryGroup: 'department',
    categorySlug: 'design_dept',
    title: 'Bento density vs calm hierarchy on desktop home screens',
    summary:
      'Comparing high-density control rooms and minimal home canvases across 18 productivity suites.',
    url: 'https://productcraft.io/bento-calm-hierarchy',
    mediaUrl: null,
    authorId: null,
    authorName: 'K. Patel',
    upvotes: 76,
    downvotes: 4,
    likes: 41,
    viewsCount: 980,
    reactions: { '👍': 17, '🎯': 11 },
    createdAt: '2026-12-20T18:20:00Z',
  },
  {
    id: 'community-1',
    sourceType: 'org',
    sourceId: 'org-acme',
    sourceName: 'Acme Product Org',
    domain: 'acme.internal',
    categoryGroup: 'department',
    categorySlug: 'engineering',
    title: 'Q4 reliability review & latency wins across EU edge',
    summary:
      'P99 sync dropped from 410ms to 128ms after moving snapshot diffing to streaming workers. Open for feedback — anonymous comments enabled.',
    url: null,
    mediaUrl: null,
    authorId: 'user-admin',
    authorName: 'Acme Engineering',
    upvotes: 64,
    downvotes: 1,
    likes: 48,
    viewsCount: 520,
    reactions: { '🚀': 27, '🔥': 14 },
    createdAt: '2026-12-21T07:50:00Z',
  },
  {
    id: 'community-2',
    sourceType: 'user',
    sourceId: 'user-elena',
    sourceName: 'Elena Vance',
    domain: 'community.rox.one',
    categoryGroup: 'topic',
    categorySlug: 'product',
    title: 'Checklist: how we run async design critiques in 20 minutes',
    summary:
      'Sharing our lightweight template for Loom + inline notes that replaced two recurring weekly meetings.',
    url: null,
    mediaUrl: null,
    authorId: 'user-elena',
    authorName: 'Elena Vance',
    upvotes: 53,
    downvotes: 2,
    likes: 37,
    viewsCount: 412,
    reactions: { '💡': 19, '👍': 12 },
    createdAt: '2026-12-20T15:10:00Z',
  },
];

export const SEEDED_FEED_COMMENTS: FeedComment[] = [
  {
    id: 'c-1',
    itemId: 'community-1',
    authorId: 'user-elena',
    authorName: 'Elena Vance',
    body: 'Huge drop in P99 — mobile startup feels noticeably snappier.',
    visibility: 'public',
    createdAt: '2026-12-21T08:02:00Z',
  },
  {
    id: 'c-2',
    itemId: 'community-1',
    authorId: 'user-dev',
    authorName: 'Devon Brooks',
    body: 'Private note: EU failover runbook still mentions the old port.',
    visibility: 'private_named',
    createdAt: '2026-12-21T08:10:00Z',
  },
  {
    id: 'c-3',
    itemId: 'community-1',
    authorId: 'user-anon-sender',
    authorName: 'Hidden Sender',
    body: 'On-call handoffs around the rollout felt rushed; a dry-run doc would help.',
    visibility: 'private_anon',
    createdAt: '2026-12-21T08:14:00Z',
  },
];

export const DEFAULT_FEED_STATE: FeedStoreState = {
  showOnHome: true,
  viewMode: 'rss',
  source: 'curated',
  subscribedCategories: ['ai', 'devtools', 'engineering', 'product'],
  subscribedOrgs: ['org-acme'],
  subscribedUsers: ['user-elena'],
  items: SEEDED_FEED_ITEMS,
  comments: SEEDED_FEED_COMMENTS,
  votesByItem: {},
  likesByItem: {},
  reactionsByItem: {},
  bookmarks: ['curated-1'],
};

/** Computes vote score delta cleanly with Reddit-style toggle/switch rules. */
export function applyVoteToItem(
  state: FeedStoreState,
  itemId: string,
  direction: -1 | 1
): FeedStoreState {
  const prev = state.votesByItem[itemId];
  const nextVote: -1 | 1 | undefined =
    prev === direction ? undefined : direction;

  const votesByItem = { ...state.votesByItem };
  if (nextVote === undefined) {
    delete votesByItem[itemId];
  } else {
    votesByItem[itemId] = nextVote;
  }

  const items = state.items.map((item) => {
    if (item.id !== itemId) return item;
    let upvotes = item.upvotes;
    let downvotes = item.downvotes;
    if (prev === 1) upvotes = Math.max(0, upvotes - 1);
    if (prev === -1) downvotes = Math.max(0, downvotes - 1);
    if (nextVote === 1) upvotes += 1;
    if (nextVote === -1) downvotes += 1;
    return { ...item, upvotes, downvotes };
  });

  return { ...state, items, votesByItem };
}

/**
 * Mirrors the server-side `rox_feed::sanitize_comment_for_viewer` ACL.
 * - `public`: visible to everyone, keeps identity.
 * - `private_named`: visible only to comment author or post author / org admin, keeps identity.
 * - `private_anon`: visible only to comment author or post author / org admin,
 *   strips `authorId = null` and `authorName = null` even for org admins.
 */
export function sanitizeCommentForViewer(
  comment: FeedComment,
  viewerId: string,
  isPostAuthorOrOrgAdmin: boolean
): FeedCommentView | null {
  const isOwnComment = comment.authorId === viewerId;

  if (comment.visibility === 'public') {
    return {
      id: comment.id,
      itemId: comment.itemId,
      authorId: comment.authorId,
      authorName: comment.authorName,
      body: comment.body,
      visibility: comment.visibility,
      createdAt: comment.createdAt,
      isOwnComment,
    };
  }

  if (!isOwnComment && !isPostAuthorOrOrgAdmin) {
    return null;
  }

  if (comment.visibility === 'private_named') {
    return {
      id: comment.id,
      itemId: comment.itemId,
      authorId: comment.authorId,
      authorName: comment.authorName,
      body: comment.body,
      visibility: comment.visibility,
      createdAt: comment.createdAt,
      isOwnComment,
    };
  }

  return {
    id: comment.id,
    itemId: comment.itemId,
    authorId: null,
    authorName: null,
    body: comment.body,
    visibility: comment.visibility,
    createdAt: comment.createdAt,
    isOwnComment,
  };
}

export function createFeedPost(
  state: FeedStoreState,
  input: {
    sourceType: 'org' | 'user';
    sourceName: string;
    domain?: string;
    categoryGroup: FeedCategoryGroupId;
    categorySlug: string;
    title: string;
    summary: string;
    mediaUrl?: string | null;
    authorId: string;
    authorName: string;
  }
): FeedStoreState {
  const newItem: FeedItem = {
    id: `post-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    sourceType: input.sourceType,
    sourceId: input.sourceType === 'org' ? input.authorId : input.authorId,
    sourceName: input.sourceName,
    domain:
      input.domain ??
      (input.sourceType === 'org' ? 'org.rox.one' : 'community.rox.one'),
    categoryGroup: input.categoryGroup,
    categorySlug: input.categorySlug,
    title: input.title.trim(),
    summary: input.summary.trim(),
    url: null,
    mediaUrl: input.mediaUrl ?? null,
    authorId: input.authorId,
    authorName: input.authorName,
    upvotes: 1,
    downvotes: 0,
    likes: 0,
    viewsCount: 1,
    reactions: {},
    createdAt: new Date().toISOString(),
  };

  return {
    ...state,
    items: [newItem, ...state.items],
    votesByItem: { ...state.votesByItem, [newItem.id]: 1 },
  };
}

export function addFeedComment(
  state: FeedStoreState,
  input: {
    itemId: string;
    authorId: string;
    authorName: string;
    body: string;
    visibility: FeedCommentVisibility;
  }
): FeedStoreState {
  const trimmed = input.body.trim();
  if (!trimmed) return state;

  const comment: FeedComment = {
    id: `c-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    itemId: input.itemId,
    authorId: input.authorId,
    authorName: input.authorName,
    body: trimmed,
    visibility: input.visibility,
    createdAt: new Date().toISOString(),
  };

  return {
    ...state,
    comments: [...state.comments, comment],
  };
}

export function toggleFeedLike(
  state: FeedStoreState,
  itemId: string
): FeedStoreState {
  const active = Boolean(state.likesByItem[itemId]);
  return {
    ...state,
    likesByItem: { ...state.likesByItem, [itemId]: !active },
    items: state.items.map((item) =>
      item.id === itemId
        ? { ...item, likes: Math.max(0, item.likes + (active ? -1 : 1)) }
        : item
    ),
  };
}

export function toggleFeedReaction(
  state: FeedStoreState,
  itemId: string,
  emoji: string
): FeedStoreState {
  const current = state.reactionsByItem[itemId] ?? [];
  const active = current.includes(emoji);
  const next = active
    ? current.filter((e) => e !== emoji)
    : [...current, emoji];

  return {
    ...state,
    reactionsByItem: { ...state.reactionsByItem, [itemId]: next },
    items: state.items.map((item) => {
      if (item.id !== itemId) return item;
      const nextCount = Math.max(
        0,
        (item.reactions[emoji] ?? 0) + (active ? -1 : 1)
      );
      return {
        ...item,
        reactions: { ...item.reactions, [emoji]: nextCount },
      };
    }),
  };
}

export function toggleFeedBookmark(
  state: FeedStoreState,
  itemId: string
): FeedStoreState {
  const exists = state.bookmarks.includes(itemId);
  return {
    ...state,
    bookmarks: exists
      ? state.bookmarks.filter((id) => id !== itemId)
      : [...state.bookmarks, itemId],
  };
}

export function incrementFeedViews(
  state: FeedStoreState,
  itemId: string
): FeedStoreState {
  return {
    ...state,
    items: state.items.map((item) =>
      item.id === itemId ? { ...item, viewsCount: item.viewsCount + 1 } : item
    ),
  };
}

export function getVisibleFeedItems(
  state: FeedStoreState,
  options?: { bookmarksOnly?: boolean }
): FeedItem[] {
  const sourceFiltered = state.items.filter((item) =>
    options?.bookmarksOnly
      ? state.bookmarks.includes(item.id)
      : state.source === 'curated'
        ? item.sourceType === 'curated'
        : item.sourceType === 'org' || item.sourceType === 'user'
  );

  if (options?.bookmarksOnly || state.subscribedCategories.length === 0) {
    return sourceFiltered;
  }

  return sourceFiltered.filter((item) =>
    state.subscribedCategories.includes(item.categorySlug)
  );
}

export function useFeedStore() {
  const [state, setState] = usePreference<FeedStoreState>(FEED_PREFERENCE_KEY, {
    default: DEFAULT_FEED_STATE,
  });

  const setShowOnHome = (showOnHome: boolean) =>
    setState((prev) => ({ ...prev, showOnHome }));

  const setViewMode = (viewMode: FeedViewMode) =>
    setState((prev) => ({ ...prev, viewMode }));

  const setSource = (source: FeedSourceFilter) =>
    setState((prev) => ({ ...prev, source }));

  const toggleCategory = (slug: string) =>
    setState((prev) => {
      const exists = prev.subscribedCategories.includes(slug);
      return {
        ...prev,
        subscribedCategories: exists
          ? prev.subscribedCategories.filter((s) => s !== slug)
          : [...prev.subscribedCategories, slug],
      };
    });

  const vote = (itemId: string, direction: -1 | 1) => {
    setState((prev) => applyVoteToItem(prev, itemId, direction));
    void getFeedApi().voteItem(itemId, direction);
  };

  const toggleLike = (itemId: string) =>
    setState((prev) => toggleFeedLike(prev, itemId));

  const toggleReaction = (itemId: string, emoji: string) =>
    setState((prev) => toggleFeedReaction(prev, itemId, emoji));

  const toggleBookmark = (itemId: string) => {
    setState((prev) => toggleFeedBookmark(prev, itemId));
    void getFeedApi().toggleBookmark(itemId);
  };

  const addView = (itemId: string) =>
    setState((prev) => incrementFeedViews(prev, itemId));

  const addComment = (input: {
    itemId: string;
    authorId: string;
    authorName: string;
    body: string;
    visibility: FeedCommentVisibility;
  }) => {
    setState((prev) => addFeedComment(prev, input));
    void getFeedApi().addComment({
      itemId: input.itemId,
      authorName: input.authorName,
      body: input.body,
      visibility: input.visibility,
    });
  };

  const publishPost = (input: {
    sourceType: 'org' | 'user';
    sourceName: string;
    domain?: string;
    categoryGroup: FeedCategoryGroupId;
    categorySlug: string;
    title: string;
    summary: string;
    mediaUrl?: string | null;
    authorId: string;
    authorName: string;
  }) => {
    setState((prev) => createFeedPost(prev, input));
    void getFeedApi().createPost({
      sourceType: input.sourceType,
      sourceName: input.sourceName,
      categoryGroup: input.categoryGroup,
      categorySlug: input.categorySlug,
      title: input.title,
      summary: input.summary,
      mediaUrl: input.mediaUrl ?? null,
      authorName: input.authorName,
    });
  };

  return {
    state,
    setState,
    setShowOnHome,
    setViewMode,
    setSource,
    toggleCategory,
    vote,
    toggleLike,
    toggleReaction,
    toggleBookmark,
    addView,
    addComment,
    publishPost,
  };
}
