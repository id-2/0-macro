import { formatLocale, t } from '@app/lib/i18n';
import { detect } from 'detect-browser';
import type { ActiveSessionItem } from './types';

/** Labels the auth service sends in English in place of a device or a place. */
const SERVER_LABEL = {
  unknownBrowser: 'Current browser session',
  pendingRegistration: 'Pending registration session',
  currentHint: 'Current session',
  registrationHint: 'Pre-passkey session',
} as const;

const BROWSER_NAMES: Partial<Record<string, string>> = {
  chrome: 'Chrome',
  crios: 'Chrome',
  'chromium-webview': 'Chrome',
  firefox: 'Firefox',
  fxios: 'Firefox',
  safari: 'Safari',
  ios: 'Safari',
  edge: 'Edge',
  'edge-chromium': 'Edge',
  'edge-ios': 'Edge',
  opera: 'Opera',
  samsung: 'Samsung Internet',
  yandexbrowser: 'Yandex Browser',
};

/** Browsers freeze the version in this string, so only the family is shown. */
function systemName(userAgent: string): string | undefined {
  if (/iPhone|iPod/.test(userAgent)) return 'iPhone';
  if (userAgent.includes('iPad')) return 'iPad';
  if (userAgent.includes('Android')) return 'Android';
  if (userAgent.includes('CrOS')) return 'ChromeOS';
  if (userAgent.includes('Windows')) return 'Windows';
  if (userAgent.includes('Macintosh')) return 'macOS';
  if (userAgent.includes('Linux')) return 'Linux';
}

/** "Chrome, macOS" for a user agent, or whichever half it still names. */
export function describeUserAgent(userAgent: string): string | undefined {
  const browser = BROWSER_NAMES[detect(userAgent)?.name ?? ''];
  return (
    [browser, systemName(userAgent)].filter(Boolean).join(', ') || undefined
  );
}

/**
 * The service keeps only the start of the user agent, which loses the browser's
 * name. When that start is this browser's own, the whole string names it.
 */
export function sessionTitle(
  session: ActiveSessionItem,
  ownUserAgent: string = navigator.userAgent
): string {
  const label = session.deviceLabel.trim();
  if (label === SERVER_LABEL.pendingRegistration) {
    return t('roxAccount.securitySessionPending');
  }
  const isOwn = session.current && ownUserAgent.startsWith(label);
  if (isOwn || label === SERVER_LABEL.unknownBrowser) {
    return (
      describeUserAgent(ownUserAgent) ??
      t('roxAccount.securitySessionThisBrowser')
    );
  }
  if (!label.startsWith('Mozilla/')) {
    return label || t('roxAccount.securitySessionUnknown');
  }
  return describeUserAgent(label) ?? t('roxAccount.securitySessionUnknown');
}

/** A server timestamp in the interface language, or the text as it came. */
export function formatSecurityDate(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(date);
}

export function sessionDescription(session: ActiveSessionItem): string {
  const hint = session.locationHint.trim();
  const isServerHint =
    hint === SERVER_LABEL.currentHint || hint === SERVER_LABEL.registrationHint;
  const lastActive =
    session.lastActiveAt &&
    t('roxAccount.securitySessionLastActive', {
      date: formatSecurityDate(session.lastActiveAt),
    });
  return [isServerHint ? '' : hint, lastActive].filter(Boolean).join(' · ');
}
