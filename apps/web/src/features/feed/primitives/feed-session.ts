import { makePersistedState } from '@app/lib/persistence';
import { createUserScopedStorage } from '@core/util/userScopedStorage';
import { createStore } from 'solid-js/store';
import {
  DEFAULT_FEED_SETTINGS,
  type FeedSettings,
  type FeedTab,
  migrateLegacyFeedSettings,
  parseFeedSettings,
} from '../core/settings';

export type FeedSection = 'posts' | 'saved' | 'categories';
export type CommentVisibility = 'public' | 'private_named' | 'private_anon';
export type CommentDraft = { body: string; visibility: CommentVisibility };
export type PostDraft = {
  title: string;
  summary: string;
  url: string;
  categorySlug: string;
};

const EMPTY_POST_DRAFT: PostDraft = {
  title: '',
  summary: '',
  url: '',
  categorySlug: 'technology',
};
const EMPTY_COMMENT_DRAFT: CommentDraft = { body: '', visibility: 'public' };

const SETTINGS_STORAGE = createUserScopedStorage('rox-feed:v2');
/** Written by the first version, before settings were kept per person. */
const LEGACY_KEY = 'macro:rox-feed:v1';

type FeedPlace = {
  section: FeedSection;
  openPostId: string | undefined;
  /** A post another surface asked to bring into view. */
  revealPostId: string | undefined;
  composerOpen: boolean;
  postDraft: PostDraft;
  commentDrafts: Record<string, CommentDraft>;
};

function readLegacySettings(): FeedSettings | undefined {
  try {
    return migrateLegacyFeedSettings(localStorage.getItem(LEGACY_KEY));
  } catch {
    // Storage can be blocked; the defaults still work.
    return undefined;
  }
}

/**
 * Where one person is in the feed. The page, the side panel and the widget
 * read the same session, so the tab, the opened post and unsent texts stay
 * as they were when the person moves between them. The choices outlive the
 * app; texts and places last until it is closed.
 */
export function createFeedSession(userId: string | undefined) {
  const [settings, setSettings] = makePersistedState(
    createStore<FeedSettings>(structuredClone(DEFAULT_FEED_SETTINGS)),
    {
      storages: {
        restore: () =>
          userId
            ? (parseFeedSettings(SETTINGS_STORAGE.read(userId)) ??
              readLegacySettings())
            : undefined,
        write: (value) => {
          if (userId) SETTINGS_STORAGE.write(userId, JSON.stringify(value));
        },
      },
    }
  );
  const [place, setPlace] = createStore<FeedPlace>({
    section: 'posts',
    openPostId: undefined,
    revealPostId: undefined,
    composerOpen: false,
    postDraft: { ...EMPTY_POST_DRAFT },
    commentDrafts: {},
  });
  const scrollOffsets = new Map<string, number>();
  const viewedPostIds = new Set<string>();

  const commentDraft = (postId: string): CommentDraft =>
    place.commentDrafts[postId] ?? EMPTY_COMMENT_DRAFT;

  return {
    settings,
    place,
    setTab: (tab: FeedTab) => {
      setSettings('tab', tab);
      setPlace('section', 'posts');
    },
    setViewMode: (viewMode: FeedSettings['viewMode']) =>
      setSettings('viewMode', viewMode),
    setShowOnHome: (showOnHome: boolean) =>
      setSettings('showOnHome', showOnHome),
    toggleCategory: (slug: string) =>
      setSettings('categories', (current) =>
        current.includes(slug)
          ? current.filter((entry) => entry !== slug)
          : [...current, slug]
      ),
    clearCategories: () => setSettings('categories', []),
    setSection: (section: FeedSection) => setPlace('section', section),
    togglePost: (postId: string) =>
      setPlace('openPostId', (open) => (open === postId ? undefined : postId)),
    /** Open a post and have the list that shows it scroll to it. */
    revealPost: (postId: string) =>
      setPlace({ section: 'posts', openPostId: postId, revealPostId: postId }),
    revealed: () => setPlace('revealPostId', undefined),
    setComposerOpen: (open: boolean) => setPlace('composerOpen', open),
    setPostDraft: (change: Partial<PostDraft>) => setPlace('postDraft', change),
    clearPostDraft: () => setPlace('postDraft', { ...EMPTY_POST_DRAFT }),
    commentDraft,
    setCommentDraft: (postId: string, change: Partial<CommentDraft>) =>
      setPlace('commentDrafts', postId, {
        ...commentDraft(postId),
        ...change,
      }),
    scrollOffset: (key: string) => scrollOffsets.get(key) ?? 0,
    setScrollOffset: (key: string, offset: number) =>
      scrollOffsets.set(key, offset),
    /** True the first time a post is opened in this session. */
    markViewed: (postId: string) => {
      if (viewedPostIds.has(postId)) return false;
      viewedPostIds.add(postId);
      return true;
    },
    forgetViewed: (postId: string) => viewedPostIds.delete(postId),
  };
}

export type FeedSession = ReturnType<typeof createFeedSession>;
