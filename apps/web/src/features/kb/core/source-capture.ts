import type { KbExternalSourceKind } from '@service-storage/generated/schemas/kbExternalSourceKind';

/** Connectors addressed by a URL (everything except an inline Telegram export). */
export type UrlCaptureSourceKind = Exclude<
  KbExternalSourceKind,
  'telegram_export'
>;

const FEED_PATH = /(^|\/)(feed|rss|atom)(\/|\.xml$|$)|\.(rss|atom|xml)$/i;

function hostMatches(host: string, domain: string): boolean {
  return host === domain || host.endsWith(`.${domain}`);
}

/**
 * Pick the server-side connector for a pasted URL: known hosts get their own
 * connector, feed-looking paths read as RSS/Atom, everything else is clipped
 * as a readable web page. Returns `null` for anything that is not http(s).
 */
export function detectCaptureSourceKind(
  rawUrl: string
): UrlCaptureSourceKind | null {
  let url: URL;
  try {
    url = new URL(rawUrl.trim());
  } catch {
    return null;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return null;

  const host = url.hostname.toLowerCase();
  if (hostMatches(host, 'youtube.com') || hostMatches(host, 'youtu.be')) {
    return 'youtube';
  }
  if (hostMatches(host, 'x.com') || hostMatches(host, 'twitter.com')) {
    return 'x_post';
  }
  if (hostMatches(host, 'arxiv.org')) return 'arxiv';
  if (hostMatches(host, 'reddit.com') || hostMatches(host, 'redd.it')) {
    return 'reddit';
  }
  if (FEED_PATH.test(url.pathname)) return 'feed';
  return 'web_page';
}

/** What the capture form will do with what is typed so far. */
export type CaptureScenario =
  | { kind: 'empty' }
  /** A URL alone: the server fetches and reads the page. */
  | { kind: 'fetch'; source: UrlCaptureSourceKind }
  | { kind: 'invalidUrl' }
  /** Pasted text with a URL: the text is kept, the URL only names its source. */
  | { kind: 'noteWithSource' }
  | { kind: 'note' }
  | { kind: 'telegram' }
  | { kind: 'telegramEmpty' };

export function captureScenario(input: {
  telegram: boolean;
  url: string;
  content: string;
}): CaptureScenario {
  const hasContent = input.content.trim().length > 0;
  if (input.telegram) {
    return { kind: hasContent ? 'telegram' : 'telegramEmpty' };
  }
  const hasUrl = input.url.trim().length > 0;
  if (hasContent) return { kind: hasUrl ? 'noteWithSource' : 'note' };
  if (!hasUrl) return { kind: 'empty' };
  const source = detectCaptureSourceKind(input.url);
  return source ? { kind: 'fetch', source } : { kind: 'invalidUrl' };
}
