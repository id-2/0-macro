import { t } from '@app/lib/i18n';
import LockIcon from '@icon/system/regular/lock.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import UsersThreeIcon from '@icon/system/regular/users-three.svg';
import { cn } from '@ui';
import { Dynamic } from 'solid-js/web';
import { match } from 'ts-pattern';
import type { AccessScope } from '../core/access-scope';

/** Who can use an item, as an icon and a short label. */
export function AccessLabel(props: {
  scope: AccessScope;
  /** Recipients an item is shared with, for the `recipients` scope. */
  shareCount?: number;
  /** Keep the text for screen readers only where the list has no room. */
  compactWhenNarrow?: boolean;
}) {
  const icon = () =>
    match(props.scope)
      .with('team', () => UsersThreeIcon)
      .with('recipients', () => UsersIcon)
      .with('private', () => LockIcon)
      .exhaustive();
  const label = () =>
    match(props.scope)
      .with('team', () => t('passwords.sharedWithTeam'))
      .with('recipients', () =>
        t('passwords.shareCount', { count: props.shareCount ?? 0 })
      )
      .with('private', () => t('passwords.private'))
      .exhaustive();
  return (
    <span class="inline-flex min-w-0 items-center gap-1">
      <Dynamic
        component={icon()}
        aria-hidden="true"
        class="size-3.5 shrink-0"
      />
      <span class={cn(props.compactWhenNarrow && '@max-md:sr-only')}>
        {label()}
      </span>
    </span>
  );
}
