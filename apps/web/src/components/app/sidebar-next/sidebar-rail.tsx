import { useCalendarPreferences } from '@app/features/calendar/utils/preferences';
import { useHasActiveChannelsCall } from '@app/features/channels-view/use-has-active-call';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  enableRoxOverhaulNav,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { hotkeyScopeNeutralAttribute } from '@core/dom-selectors';
import { cn } from '@ui';
import { For, Match, Suspense, Switch } from 'solid-js';
import { useNavigationUnread } from '../use-navigation-unread';
import { SidebarRailCreateButton } from './create-button';
import { getLeftDensity } from './density-config';
import { FooterActions } from './footer-actions';
import { ListNav, type ListNavProps } from './list-nav';
import { MoreMenu } from './more-menu';
import { visibleNavItems } from './nav-items';
import { useNextMeetingBadge } from './queries/use-next-meeting-badge';
import { ReturnToCallButton } from './return-to-call-button';
import { SearchRailButton } from './search-bar-button';
import { useNavItemGates } from './use-nav-item-gates';
import { useSidebarPrefs } from './use-sidebar-prefs';

function ChannelsListNav(props: Omit<ListNavProps, 'activeCall'>) {
  const hasActiveCall = useHasActiveChannelsCall();
  return <ListNav {...props} activeCall={hasActiveCall()} />;
}

function CalendarListNav(props: Omit<ListNavProps, 'badge'>) {
  const badge = useNextMeetingBadge();
  return <ListNav {...props} badge={badge()?.label} />;
}

/**
 * The app sidebar: a single always-narrow column of 40px icon buttons, labels
 * in tooltips.
 *
 * Always narrow by design — there is no slim mode or hover-peek overlay.
 * `cmd+.` toggles navigation in the active workspace. The `g`-prefixed
 * nav shortcuts are registered by `GoToHotkeys`, which `Layout` mounts
 * separately. Each button's tooltip carries its shortcut, and after `g` is
 * pressed each button shows its destination key in a corner badge.
 */
export const SidebarRail = () => {
  const gates = useNavItemGates();
  const { prefs } = useSidebarPrefs();
  const overhaul = () => isFeatureEnabled(enableRoxOverhaulNav);
  const density = () => prefs().density;
  const iconSet = () => prefs().iconSet;
  const leftSpec = () => getLeftDensity(density());
  const analytics = useAnalytics();
  const layout = useSplitLayout();
  const hasUnread = useNavigationUnread();
  const [calendarPreferences] = useCalendarPreferences();

  const _openHome = (event: MouseEvent) => {
    if (event.button !== 0) return;
    event.preventDefault();
    analytics.track('sidebar_click', { view: 'home' });
    navigateToSidebarView({
      viewId: 'home',
      shiftKey: event.shiftKey,
      openWithSplit: layout.openWithSplit,
      referredFrom: 'sidebar',
    });
    globalSplitManager()?.returnFocus();
  };

  return (
    <div
      {...hotkeyScopeNeutralAttribute}
      data-ui="sidebar-rail"
      data-nav-position="left"
      data-nav-density={density()}
      data-icon-set={iconSet()}
      style={overhaul() ? { width: `${leftSpec().width}px` } : undefined}
      class={cn(
        'relative flex h-full shrink-0 flex-col items-center overflow-hidden px-1.5 pb-3 pt-2',
        overhaul()
          ? 'bg-[var(--color-rail-bg)] border-r border-[var(--color-rail-edge)]'
          : 'w-14 gap-1 bg-page px-2'
      )}
    >
      <div
        class="flex w-full shrink-0 flex-col items-center"
        style={overhaul() ? { gap: `${leftSpec().gap}px` } : { gap: '4px' }}
      >
        <SidebarRailCreateButton
          density={density()}
          placement="left"
          iconSet={iconSet()}
          overhaul={overhaul()}
        />
        <SearchRailButton
          density={density()}
          placement="left"
          iconSet={iconSet()}
          overhaul={overhaul()}
        />
      </div>

      <nav class="min-h-0 w-full overflow-y-auto pt-3">
        <ul
          class="flex w-full flex-col items-center"
          style={overhaul() ? { gap: `${leftSpec().gap}px` } : { gap: '4px' }}
        >
          <For each={visibleNavItems(gates())}>
            {(item) => (
              <li class="flex w-full justify-center">
                <Switch
                  fallback={
                    <ListNav
                      item={item}
                      unread={hasUnread(item.id)}
                      placement="left"
                      density={density()}
                      iconSet={iconSet()}
                      overhaul={overhaul()}
                    />
                  }
                >
                  <Match when={item.id === 'channels'}>
                    <Suspense
                      fallback={
                        <ListNav
                          item={item}
                          unread={hasUnread(item.id)}
                          placement="left"
                          density={density()}
                          iconSet={iconSet()}
                          overhaul={overhaul()}
                        />
                      }
                    >
                      <ChannelsListNav
                        item={item}
                        unread={hasUnread(item.id)}
                        placement="left"
                        density={density()}
                        iconSet={iconSet()}
                        overhaul={overhaul()}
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
                          placement="left"
                          density={density()}
                          iconSet={iconSet()}
                          overhaul={overhaul()}
                        />
                      }
                    >
                      <CalendarListNav
                        item={item}
                        placement="left"
                        density={density()}
                        iconSet={iconSet()}
                        overhaul={overhaul()}
                      />
                    </Suspense>
                  </Match>
                </Switch>
              </li>
            )}
          </For>
        </ul>
      </nav>

      <MoreMenu gates={gates()} />

      <div class="min-h-0 flex-1" />

      <ReturnToCallButton />
      <FooterActions />
    </div>
  );
};
