// The states of a handoff and what each one ends as are ported from OpenBot
// (CopilotKit/OpenBot, MIT; see ./LICENSE).

/** `view` only shows the screen; `control` also sends clicks and typing. */
export type ScreenMode = 'view' | 'control';

export type HelpStatus =
  | 'waiting'
  | 'taken'
  | 'completed'
  | 'cancelled'
  | 'expired'
  | 'interrupted';

/** What a bot asks its owner to do in its browser. */
export type HelpRequest = {
  id: string;
  /** What it needs, in its own words. */
  reason: string;
  status: HelpStatus;
  createdAt: string;
  expiresAt: string;
};

export type BrowserSession = {
  id: string;
  /** The site on the screen; null while no page is open. */
  host: string | null;
  /** The page's address, without its query. */
  url: string | null;
  /** Changes when another tab comes on screen, such as a sign-in's own window.
   *  Null or absent while the server doesn't know. */
  tab?: string | null;
  openedAt: string;
  /** `waiting` for the owner, or `taken` by them; the bot acts in neither. */
  state: 'working' | 'waiting' | 'taken';
  request: HelpRequest | null;
};

export type BotBrowser = {
  /** Whether this Rox can open browsers for bots at all. */
  available: boolean;
  session: BrowserSession | null;
};

/** How the owner gives the browser back: did what was asked, or did not. */
export type HandBack = 'done' | 'cancelled';

/** How long the owner keeps control without input, and at most. */
export const CONTROL_LIMITS = { idleMinutes: 10, totalMinutes: 60 } as const;

export function requestOpen(request: HelpRequest | null | undefined): boolean {
  return request?.status === 'waiting' || request?.status === 'taken';
}

export type AnsweredRequest = { id: string; as: HandBack };

/**
 * The request to show in a chat: the open one, and how it ended for as long as
 * the chat stays on screen. One that was over before the chat opened is left
 * out. The answer given here says how a request ended when the browser closed
 * before the server could.
 */
export function followRequest(
  followed: HelpRequest | undefined,
  browser: BotBrowser | undefined,
  answered?: AnsweredRequest
): HelpRequest | undefined {
  if (!browser) return followed;
  const current = browser.session?.request ?? undefined;
  if (current && requestOpen(current)) return current;
  if (!followed) return undefined;
  if (current?.id === followed.id) return current;
  if (!requestOpen(followed)) return followed;
  if (answered?.id === followed.id)
    return {
      ...followed,
      status: answered.as === 'done' ? 'completed' : 'cancelled',
    };
  return { ...followed, status: 'interrupted' };
}

function parseUrl(value: string): URL | undefined {
  try {
    return new URL(value);
  } catch {
    return undefined;
  }
}

/**
 * Whether an address may be shown as a bot's screen: Cloudflare's live view
 * and nothing else, so an answer gone wrong never frames another page.
 */
export function isScreenLink(value: string): boolean {
  const url = parseUrl(value);
  return (
    url?.protocol === 'https:' &&
    (url.hostname === 'browser.run' || url.hostname.endsWith('.browser.run'))
  );
}

/** A site the bot may visit, with its login there if it has one. */
export type SiteAccess = {
  site: string;
  /** Off the list, but a login is still kept for it. */
  unlisted?: boolean;
  login?: { savedAt: string; expiresAt: string };
};

export function siteAccess(
  sites: readonly { site: string }[],
  logins: readonly { site: string; savedAt: string; expiresAt: string }[]
): SiteAccess[] {
  const loginOf = new Map(
    logins.map(({ site, savedAt, expiresAt }) => [site, { savedAt, expiresAt }])
  );
  const listed = new Set(sites.map(({ site }) => site));
  return [
    ...sites.map(({ site }) => ({ site, login: loginOf.get(site) })),
    ...logins
      .filter(({ site }) => !listed.has(site))
      .map(({ site }) => ({ site, unlisted: true, login: loginOf.get(site) })),
  ];
}

/**
 * The domain name in what a person typed or pasted: a name or a whole address,
 * in the ASCII form the server takes. Undefined when there is none.
 */
export function siteFrom(typed: string): string | undefined {
  const text = typed.trim();
  if (!text || /\s/.test(text)) return undefined;
  const address = /^https?:\/\//i.test(text) ? text : `https://${text}`;
  const host = parseUrl(address)?.hostname.replace(/\.$/, '');
  if (!host) return undefined;
  const isAddress = /^[\d.]+$/.test(host) || host.includes(':');
  return host.includes('.') && !isAddress ? host : undefined;
}
