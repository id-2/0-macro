import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { t } from '@app/lib/i18n';
import { UserIcon } from '@core/component/UserIcon';
import { useSettingsState } from '@core/constant/SettingsState';
import { useEmail, useUserId } from '@core/context/user';
import { isRealNamePart, useOwnUserName } from '@queries/auth/user-name-self';
import { Button, cn, pressHandlers } from '@ui';
import { createMemo, Show } from 'solid-js';

/** The signed-in person's photo. Opens the Account page of Settings. */
export const AccountButton = (props: {
  placement: 'left' | 'top';
  active: boolean;
}) => {
  const analytics = useAnalytics();
  const { openSettings, openSettingsInSplit } = useSettingsState();
  const userId = useUserId();
  const email = useEmail();
  const userName = useOwnUserName();

  // Prefer the user's real name (first/last); fall back to their email.
  const accountName = createMemo(() => {
    const name = userName();
    const parts = [name?.first_name, name?.last_name]
      .map((part) => part?.trim())
      .filter((part): part is string => isRealNamePart(part));
    return parts.length > 0 ? parts.join(' ') : email();
  });
  const description = () => {
    const name = accountName();
    return name ? t('nav.signedInAs', { name }) : undefined;
  };

  const open = (event: MouseEvent) => {
    event.preventDefault();
    analytics.track('sidebar_click', { view: 'account' });
    if (event.shiftKey) openSettingsInSplit('Account');
    else openSettings('Account');
  };

  return (
    <Button
      aria-label={t('nav.account')}
      aria-description={description()}
      variant="ghost"
      size="icon-md"
      class="size-10 shrink-0 cursor-default rounded-xl"
      tooltip={{
        content: description() ?? t('nav.account'),
        placement: props.placement === 'top' ? 'bottom' : 'right',
      }}
      draggable={false}
      aria-current={props.active ? 'page' : undefined}
      data-active={props.active ? '' : undefined}
      data-sidebar-next-item="account"
      {...pressHandlers(open)}
    >
      <span
        class={cn(
          'pointer-events-none size-6.5 rounded-full ring-offset-2 ring-offset-[var(--color-rail-bg)]',
          props.active && 'ring-1 ring-[var(--color-rail-active-ink)]'
        )}
      >
        <Show
          when={userId()}
          fallback={<span class="block size-full rounded-full bg-ink/10" />}
        >
          {(id) => (
            <UserIcon id={id()} size="fill" suppressClick showTooltip={false} />
          )}
        </Show>
      </span>
    </Button>
  );
};
