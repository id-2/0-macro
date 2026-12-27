import { formatLocale, t } from '@app/lib/i18n';
import type { FeedPost } from '@queries/rox-feed/rox-feed';
import { match } from 'ts-pattern';

export function compactCount(count: number): string {
  return new Intl.NumberFormat(formatLocale(), {
    notation: 'compact',
    maximumFractionDigits: 1,
  }).format(count);
}

/** The day a post or comment appeared, with the year once it is another one. */
export function shortDate(iso: string, now = new Date()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '';
  return new Intl.DateTimeFormat(formatLocale(), {
    day: 'numeric',
    month: 'short',
    year: date.getFullYear() === now.getFullYear() ? undefined : 'numeric',
  }).format(date);
}

export function fullDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '';
  return new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'long',
    timeStyle: 'short',
  }).format(date);
}

/** What the source of a post is to the reader. */
export function sourceRoleLabel(
  post: Pick<FeedPost, 'sourceType' | 'sourceRole'>
): string {
  return match(post)
    .with({ sourceType: 'user' }, () => t('feed.roleMember'))
    .with({ sourceType: 'org' }, () => t('feed.roleOrganization'))
    .with({ sourceRole: 'rox' }, () => t('feed.roleRox'))
    .with({ sourceRole: 'partner' }, () => t('feed.rolePartner'))
    .otherwise(() => t('feed.roleExternal'));
}
