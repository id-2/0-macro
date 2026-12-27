import { z } from 'zod';

const FEED_TABS = ['all', 'rox', 'community'] as const;

/** Which posts a feed shows: both kinds together, or one of them. */
export type FeedTab = (typeof FEED_TABS)[number];
/** A compact list of headlines, or cards with text and pictures. */
export type FeedViewMode = 'rss' | 'cards';

const settingsSchema = z.object({
  tab: z.enum(FEED_TABS).catch('all'),
  viewMode: z.enum(['rss', 'cards']).catch('rss'),
  showOnHome: z.boolean().catch(true),
  /** Chosen categories; none chosen means every category. */
  categories: z.array(z.string()).catch([]),
});

/** What the feed remembers for a person on this device. */
export type FeedSettings = z.infer<typeof settingsSchema>;

export const DEFAULT_FEED_SETTINGS: FeedSettings = {
  tab: 'all',
  viewMode: 'rss',
  showOnHome: true,
  categories: [],
};

const legacySchema = z.object({
  source: z.enum(['curated', 'community']).optional().catch(undefined),
  viewMode: z.enum(['rss', 'cards']).catch('rss'),
  showOnHome: z.boolean().catch(true),
  subscribedCategories: z.array(z.string()).catch([]),
});

/** What the first version of the feed subscribed everyone to. */
const LEGACY_DEFAULT_CATEGORIES = 'ai,devtools,engineering,product';

function readJson(raw: string | null): unknown {
  if (raw === null) return undefined;
  try {
    return JSON.parse(raw);
  } catch {
    return undefined;
  }
}

export function parseFeedSettings(
  raw: string | null
): FeedSettings | undefined {
  const parsed = settingsSchema.safeParse(readJson(raw));
  return parsed.success ? parsed.data : undefined;
}

/**
 * Settings saved by the first version of the feed. That version kept its
 * sample posts and their counters in the same place; those are left behind.
 */
export function migrateLegacyFeedSettings(
  raw: string | null
): FeedSettings | undefined {
  const parsed = legacySchema.safeParse(readJson(raw));
  if (!parsed.success) return undefined;
  const { source, viewMode, showOnHome, subscribedCategories } = parsed.data;
  const untouched =
    [...subscribedCategories].sort().join(',') === LEGACY_DEFAULT_CATEGORIES;
  return {
    // The old feed always opened on Rox posts, so only the other choice
    // says anything about the person.
    tab: source === 'community' ? 'community' : 'all',
    viewMode,
    showOnHome,
    categories: untouched ? [] : subscribedCategories,
  };
}
