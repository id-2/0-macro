import { ManagedByIndicator } from '@app/features/account-manager/managed-by-indicator';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { AdditiveSlot } from '@app/lib/extension-host/views/extension-slot';
import { t } from '@app/lib/i18n';
import { globalSplitManager } from '@app/signal/splitLayout';
import { SidebarOpenInSplitMenu } from '@components/app/app-sidebar/sidebar';
import { OPEN } from '@core/constant/availability';
import { useSettingsState } from '@core/constant/SettingsState';
import { useSettingsTabAvailable } from '@core/constant/settingsTabsConfig';
import { TOKENS } from '@core/hotkey/tokens';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { isDesktopPlatform } from '@core/util/platform';
import GearFillIcon from '@icon/system/fill/gear-fill.svg';
import DownloadIcon from '@icon/system/regular/download-simple.svg';
import GearIcon from '@icon/system/regular/gear.svg';
import { Button, cn, pressHandlers } from '@ui';
import { Show } from 'solid-js';
import { AccountButton } from './account-button';
import { useAppUpdate } from './app-update';
import { HelpMenu } from './help-menu';
import { NavGlyph } from './nav-glyph';
import { UpdateButton } from './update-button';

const SETTINGS_CONTENT = { type: 'component', id: 'settings' } as const;

const isSettingsActive = () => {
  const content = globalSplitManager()?.activeSplit()?.content();
  return (
    content?.type === SETTINGS_CONTENT.type &&
    content.id === SETTINGS_CONTENT.id
  );
};

/**
 * Opens the Downloads settings page (desktop installers and the phone app's
 * QR codes). Drawn like Help and Settings beside it, and hidden wherever the
 * page is unavailable or has nothing to download yet. The desktop app is
 * already installed, so it keeps the page in Settings but not on the rail.
 */
export const DownloadsButton = (props: { placement?: 'left' | 'top' }) => {
  const analytics = useAnalytics();
  const { openSettings, openSettingsInSplit, activeTabId } = useSettingsState();
  const isTabAvailable = useSettingsTabAvailable();

  const isActive = () => isSettingsActive() && activeTabId() === 'Downloads';

  const open = (event: MouseEvent) => {
    event.preventDefault();
    analytics.track('sidebar_click', { view: 'downloads' });
    if (event.shiftKey) openSettingsInSplit('Downloads');
    else openSettings('Downloads');
  };

  return (
    <Show
      when={
        !isDesktopPlatform() &&
        (OPEN.installers.length > 0 || OPEN.phoneApps.length > 0) &&
        isTabAvailable('Downloads')
      }
    >
      <Button
        aria-label={t('nav.downloads')}
        variant="ghost"
        size="icon-md"
        class={cn(
          'size-10 cursor-default rounded-xl',
          isActive() && 'bg-hover text-ink'
        )}
        tooltip={{
          content: t('nav.downloads'),
          placement: props.placement === 'top' ? 'bottom' : 'right',
        }}
        draggable={false}
        aria-current={isActive() ? 'page' : undefined}
        data-active={isActive() ? '' : undefined}
        data-sidebar-next-item="downloads"
        {...pressHandlers(open)}
      >
        <NavGlyph icon={DownloadIcon} class="size-4.5" />
      </Button>
    </Show>
  );
};

/** A ready app update, wherever the navigation is placed. */
export const ReadyUpdateButton = () => {
  const update = useAppUpdate();
  // Keyed by id: a new update remounts the button, so its popover opens again.
  return (
    <Show when={!isTouchDevice() && update()?.id} keyed>
      {(_id) => (
        <Show when={update()}>
          {(current) => <UpdateButton update={current} />}
        </Show>
      )}
    </Show>
  );
};

/**
 * The rail's bottom actions: a ready app update, Downloads (in a browser),
 * help, the agent acting as this account (while one is), Settings, and last the account's photo, so people with several
 * accounts can tell which one they are in. The photo opens the Account page.
 */
export const FooterActions = (props: {
  onMenuOpenChange?: (open: boolean) => void;
}) => {
  const analytics = useAnalytics();
  const { openSettings, openSettingsInSplit, settingsOpen, activeTabId } =
    useSettingsState();

  // An open settings split keeps its section; a fresh open lands on Account.
  const currentTab = () => (settingsOpen() ? activeTabId() : undefined);
  const accountActive = () => isSettingsActive() && activeTabId() === 'Account';
  // One of the two buttons is the current page, never both.
  const settingsActive = () => isSettingsActive() && !accountActive();

  const open = (event: MouseEvent) => {
    event.preventDefault();
    analytics.track('sidebar_click', { view: 'settings' });
    if (event.shiftKey) openSettingsInSplit(currentTab());
    else openSettings(currentTab());
  };

  return (
    <div class="flex w-full shrink-0 flex-col items-center gap-0.5">
      <div class="flex w-full flex-col items-center gap-1 empty:hidden">
        <AdditiveSlot slot="sidebar-footer-disclosure" props={{}} />
      </div>
      <ReadyUpdateButton />
      <DownloadsButton />
      <HelpMenu />
      <ManagedByIndicator compact />
      <SidebarOpenInSplitMenu
        content={() => SETTINGS_CONTENT}
        // Route through settings state so the menu reuses an open settings
        // split (there is only ever one) and keeps its section.
        onOpenCurrentSplit={() => openSettings(currentTab())}
        onOpenNewSplit={() => openSettingsInSplit(currentTab())}
        onOpenChange={props.onMenuOpenChange}
        triggerClass="size-10"
      >
        <Button
          aria-label={t('nav.settings')}
          variant="ghost"
          size="icon-md"
          class={cn(
            'size-10 cursor-default rounded-xl',
            settingsActive() && 'bg-hover text-ink'
          )}
          tooltip={{
            content: t('nav.settings'),
            placement: 'right',
            hotkey: TOKENS.global.toggleSettings,
          }}
          draggable={false}
          aria-current={settingsActive() ? 'page' : undefined}
          data-active={settingsActive() ? '' : undefined}
          data-sidebar-next-item="settings"
          {...pressHandlers(open)}
        >
          <NavGlyph
            icon={GearIcon}
            iconActive={GearFillIcon}
            filled={settingsActive()}
            class="size-4.5"
          />
        </Button>
      </SidebarOpenInSplitMenu>
      <AccountButton placement="left" active={accountActive()} />
    </div>
  );
};
