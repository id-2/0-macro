import { useCalendarPreferences } from '@app/features/calendar/utils/preferences';
import { useHasActiveChannelsCall } from '@app/features/channels-view/use-has-active-call';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { t } from '@app/lib/i18n';
import { globalSplitManager } from '@app/signal/splitLayout';
import { SidebarOpenInSplitMenu } from '@components/app/app-sidebar/sidebar';
import { enableTimeTracking } from '@core/constant/featureFlags';
import { useSettingsState } from '@core/constant/SettingsState';
import {
  appNavigationAttribute,
  hotkeyScopeNeutralAttribute,
} from '@core/dom-selectors';
import { TOKENS } from '@core/hotkey/tokens';
import { lazyNamed } from '@core/util/lazyNamed';
import GearFillIcon from '@icon/system/fill/gear-fill.svg';
import GearIcon from '@icon/system/regular/gear.svg';
import { Button, cn, pressHandlers } from '@ui';
import { For, Match, Show, Suspense, Switch } from 'solid-js';
import { useNavigationUnread } from '../use-navigation-unread';
import { AccountButton } from './account-button';
import { BrandButton } from './brand-button';
import { SidebarRailCreateButton } from './create-button';
import { ACTION_GLYPH_SIZE, getTopDensity } from './density-config';
import { DownloadsButton, ReadyUpdateButton } from './footer-actions';
import { HelpMenu } from './help-menu';
import { ListNav, type ListNavProps } from './list-nav';
import { MoreMenu } from './more-menu';
import { NavGlyph } from './nav-glyph';
import { visibleNavItems } from './nav-items';
import { useNextMeetingBadge } from './queries/use-next-meeting-badge';
import { ReturnToCallButton } from './return-to-call-button';
import { SearchRailButton } from './search-bar-button';
import { useNavItemGates } from './use-nav-item-gates';
import { useSidebarPrefs } from './use-sidebar-prefs';

const RunningTimerRail = lazyNamed(
  () => import('../../../features/time-tracking/running-timer-indicator'),
  'RunningTimerRail'
);

const SETTINGS_CONTENT = { type: 'component', id: 'settings' } as const;

const isSettingsActive = () => {
  const content = globalSplitManager()?.activeSplit()?.content();
  return (
    content?.type === SETTINGS_CONTENT.type &&
    content.id === SETTINGS_CONTENT.id
  );
};

function ChannelsTopNav(props: Omit<ListNavProps, 'activeCall'>) {
  const hasActiveCall = useHasActiveChannelsCall();
  return <ListNav {...props} activeCall={hasActiveCall()} />;
}

function CalendarTopNav(props: Omit<ListNavProps, 'badge'>) {
  const badge = useNextMeetingBadge();
  return <ListNav {...props} badge={badge()?.label} />;
}

/**
 * Horizontal top navigation bar alternative to `SidebarRail`.
 * Supports the 5 TOP_DENS presets (A–E), V2->V5 Create/Search buttons,
 * Rune/Phosphor icons, and macOS Tauri overlay titlebar safe left inset.
 */
export const TopNavBar = () => {
  const gates = useNavItemGates();
  const { prefs } = useSidebarPrefs();
  const analytics = useAnalytics();
  const unread = useNavigationUnread();
  const [calendarPreferences] = useCalendarPreferences();
  const { openSettings, openSettingsInSplit, settingsOpen, activeTabId } =
    useSettingsState();

  const timeTrackingFlag = useFeatureFlag(enableTimeTracking);
  const density = () => prefs().density;
  const iconSet = () => prefs().iconSet;
  const topSpec = () => getTopDensity(density());

  const accountActive = () => isSettingsActive() && activeTabId() === 'Account';
  const settingsActive = () => isSettingsActive() && !accountActive();

  const currentTab = () => (settingsOpen() ? activeTabId() : undefined);

  const openSettingsAction = (event: MouseEvent) => {
    event.preventDefault();
    analytics.track('sidebar_click', { view: 'settings' });
    if (event.shiftKey) openSettingsInSplit(currentTab());
    else openSettings(currentTab());
  };

  return (
    <header
      {...hotkeyScopeNeutralAttribute}
      data-ui="top-nav-bar"
      data-nav-position="top"
      data-nav-density={density()}
      data-icon-set={iconSet()}
      style={{ height: `${topSpec().height}px` }}
      class={cn(
        'relative flex w-full shrink-0 items-center justify-between gap-2 overflow-hidden bg-[var(--color-rail-bg)] px-3'
      )}
    >
      {/* Left: Create & Search */}
      <div class="flex shrink-0 items-center gap-1.5">
        <BrandButton placement="top" />
        <SidebarRailCreateButton
          density={density()}
          placement="top"
          iconSet={iconSet()}
          overhaul
        />
        <SearchRailButton
          density={density()}
          placement="top"
          iconSet={iconSet()}
          overhaul
        />
      </div>

      {/* Center: Primary navigation items. They scroll when they don't fit;
          the More menu stays outside the scroller so it is always in reach. */}
      <nav
        {...appNavigationAttribute}
        aria-label={t('nav.navigation')}
        data-tauri-drag-region
        class="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <ul class="flex shrink-0 items-center gap-1">
          <For each={visibleNavItems(gates())}>
            {(item) => (
              <li class="flex shrink-0">
                <Switch
                  fallback={
                    <ListNav
                      item={item}
                      unread={unread.has(item.id)}
                      unreadCount={unread.count(item.id)}
                      placement="top"
                      density={density()}
                      iconSet={iconSet()}
                      overhaul
                    />
                  }
                >
                  <Match when={item.id === 'channels'}>
                    <Suspense
                      fallback={
                        <ListNav
                          item={item}
                          unread={unread.has(item.id)}
                          unreadCount={unread.count(item.id)}
                          placement="top"
                          density={density()}
                          iconSet={iconSet()}
                          overhaul
                        />
                      }
                    >
                      <ChannelsTopNav
                        item={item}
                        unread={unread.has(item.id)}
                        unreadCount={unread.count(item.id)}
                        placement="top"
                        density={density()}
                        iconSet={iconSet()}
                        overhaul
                      />
                    </Suspense>
                  </Match>
                  <Match
                    when={
                      item.id === 'calendar' &&
                      calendarPreferences.showNextMeetingBadge
                    }
                  >
                    <Suspense
                      fallback={
                        <ListNav
                          item={item}
                          placement="top"
                          density={density()}
                          iconSet={iconSet()}
                          overhaul
                        />
                      }
                    >
                      <CalendarTopNav
                        item={item}
                        placement="top"
                        density={density()}
                        iconSet={iconSet()}
                        overhaul
                      />
                    </Suspense>
                  </Match>
                </Switch>
              </li>
            )}
          </For>
        </ul>
      </nav>
      <div class="shrink-0">
        <MoreMenu gates={gates()} overflowItems={[]} />
      </div>

      {/* Right: Return-to-call, Settings & Profile */}
      <div class="flex shrink-0 items-center gap-1.5">
        <ReturnToCallButton />
        <Show when={timeTrackingFlag().enabled}>
          <Suspense fallback={null}>
            <RunningTimerRail />
          </Suspense>
        </Show>
        <ReadyUpdateButton />
        <DownloadsButton placement="top" />
        <HelpMenu placement="top" />
        <SidebarOpenInSplitMenu
          content={() => SETTINGS_CONTENT}
          onOpenCurrentSplit={() => openSettings(currentTab())}
          onOpenNewSplit={() => openSettingsInSplit(currentTab())}
          triggerClass="w-auto h-auto"
        >
          <Button
            aria-label={t('nav.settings')}
            variant="ghost"
            size="icon-md"
            style={{
              height: `${Math.max(28, topSpec().height - 10)}px`,
            }}
            class={cn(
              'flex w-auto cursor-default items-center gap-1.5 rounded-xl px-2',
              'transition-transform duration-150 ease-[cubic-bezier(0.34,1.56,0.64,1)]',
              'active:scale-[0.92] motion-reduce:transition-none motion-reduce:active:scale-100',
              settingsActive()
                ? 'bg-[var(--color-rail-active)] text-[var(--color-rail-active-ink)]'
                : 'text-[var(--color-rail-ink-muted)] hover:bg-[var(--color-rail-hover)] hover:text-[var(--color-rail-ink)]'
            )}
            tooltip={{
              content: t('nav.settings'),
              placement: 'bottom',
              hotkey: TOKENS.global.toggleSettings,
            }}
            draggable={false}
            aria-current={settingsActive() ? 'page' : undefined}
            data-active={settingsActive() ? '' : undefined}
            data-sidebar-next-item="settings"
            {...pressHandlers(openSettingsAction)}
          >
            <NavGlyph
              icon={GearIcon}
              iconActive={GearFillIcon}
              filled={settingsActive()}
              itemId="settings"
              iconSet={iconSet()}
              size={ACTION_GLYPH_SIZE}
              class="size-5"
            />
          </Button>
        </SidebarOpenInSplitMenu>
        <AccountButton placement="top" active={accountActive()} />
      </div>
    </header>
  );
};
