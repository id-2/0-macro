import { useCalendarPreferences } from '@app/features/calendar/utils/preferences';
import { useHasActiveChannelsCall } from '@app/features/channels-view/use-has-active-call';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { useOptionalExtensionHost } from '@app/lib/extension-host/context/extension-host-context';
import { openExtensionPanel } from '@app/lib/extension-host/extension-host';
import type { RegistryRow } from '@app/lib/extension-host/primitives/registries';
import { RAIL_PANEL_ICONS } from '@app/lib/extension-host/rail-icons.generated';
import { t } from '@app/lib/i18n';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  enableExtensionSurfacesV2,
  enableRoxOverhaulNav,
  enableTimeTracking,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import {
  appNavigationAttribute,
  hotkeyScopeNeutralAttribute,
} from '@core/dom-selectors';
import { lazyNamed } from '@core/util/lazyNamed';
import DotsThreeIcon from '@icon/system/regular/dots-three.svg';
import PuzzlePieceIcon from '@icon/system/regular/puzzle-piece.svg';
import { createResizeObserver } from '@solid-primitives/resize-observer';
import { Button, cn, Dropdown } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  Match,
  Show,
  Suspense,
  Switch,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { useNavigationUnread } from '../use-navigation-unread';
import { SidebarRailCreateButton } from './create-button';
import { getLeftDensity } from './density-config';
import { FooterActions } from './footer-actions';
import { ListNav, type ListNavProps } from './list-nav';
import { MoreMenu } from './more-menu';
import type { NavIcon } from './nav-glyph';
import { visibleNavItems } from './nav-items';
import { useNextMeetingBadge } from './queries/use-next-meeting-badge';
import { railExtensionZone, railNavFitCount } from './rail-fit';
import { ReturnToCallButton } from './return-to-call-button';
import { SearchRailButton } from './search-bar-button';
import { useNavItemGates } from './use-nav-item-gates';
import { useSidebarPrefs } from './use-sidebar-prefs';

const RunningTimerRail = lazyNamed(
  () => import('../../../features/time-tracking/running-timer-indicator'),
  'RunningTimerRail'
);

function ChannelsListNav(props: Omit<ListNavProps, 'activeCall'>) {
  const hasActiveCall = useHasActiveChannelsCall();
  return <ListNav {...props} activeCall={hasActiveCall()} />;
}

function CalendarListNav(props: Omit<ListNavProps, 'badge'>) {
  const badge = useNextMeetingBadge();
  return <ListNav {...props} badge={badge()?.label} />;
}

type RailPanelRow = RegistryRow<'panel'>;

function railExtensionIcon(name: string | undefined): NavIcon {
  return (name && RAIL_PANEL_ICONS[name]) || PuzzlePieceIcon;
}

function railPanelTitle(row: RailPanelRow): string {
  return t(
    `${row.namespace}.${row.contribution.titleKey}` as Parameters<typeof t>[0]
  );
}

function openRailPanel(row: RailPanelRow) {
  openExtensionPanel(row.packageId, row.contribution.id);
  globalSplitManager()?.returnFocus();
}

function isRailPanelActive(row: RailPanelRow): boolean {
  const active = globalSplitManager()?.activeSplit()?.content();
  return (
    active?.type === 'component' &&
    active.id === 'extension-view' &&
    active.params?.extension === row.packageId &&
    active.params?.view === row.contribution.id
  );
}

function ExtensionRailButton(props: { row: RailPanelRow }) {
  const title = () => railPanelTitle(props.row);
  const isActive = () => isRailPanelActive(props.row);
  return (
    <li class="flex">
      <Button
        aria-label={title()}
        variant="ghost"
        size="icon-md"
        class={cn(
          'size-10 cursor-default rounded-xl',
          isActive() && 'bg-hover text-ink'
        )}
        tooltip={{ content: title(), placement: 'right' }}
        draggable={false}
        aria-current={isActive() ? 'page' : undefined}
        data-active={isActive() ? '' : undefined}
        data-sidebar-extension-item={props.row.key}
        onClick={() => openRailPanel(props.row)}
      >
        <Dynamic
          component={railExtensionIcon(props.row.contribution.icon)}
          aria-hidden="true"
          class="size-5"
        />
      </Button>
    </li>
  );
}

/** Extension panels past the rail's limit, in a menu of the zone's own. */
function ExtensionRailOverflow(props: { rows: readonly RailPanelRow[] }) {
  return (
    <li class="flex">
      <Dropdown placement="right-start" gutter={6}>
        <Dropdown.Trigger
          aria-label={t('nav.moreOptions')}
          variant="ghost"
          size="icon-md"
          class="size-10 shrink-0 cursor-default rounded-xl"
          tooltip={{ content: t('nav.moreOptions'), placement: 'right' }}
          draggable={false}
          data-sidebar-extension-overflow
        >
          <DotsThreeIcon class="size-5" />
        </Dropdown.Trigger>
        <Dropdown.Content class="min-w-[14rem]">
          <Dropdown.Group>
            <For each={props.rows}>
              {(row) => (
                <Dropdown.Item
                  class="gap-2"
                  data-sidebar-extension-item={row.key}
                  onSelect={() => openRailPanel(row)}
                >
                  <Dynamic
                    component={railExtensionIcon(row.contribution.icon)}
                    class="size-4 shrink-0 text-ink-muted"
                  />
                  <span class="flex-1 truncate text-ink">
                    {railPanelTitle(row)}
                  </span>
                </Dropdown.Item>
              )}
            </For>
          </Dropdown.Group>
        </Dropdown.Content>
      </Dropdown>
    </li>
  );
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
 *
 * Buttons that don't fit the window's height move into the More menu, so the
 * rail never cuts one in half.
 */
export const SidebarRail = () => {
  const gates = useNavItemGates();
  const { prefs } = useSidebarPrefs();
  const overhaul = () => isFeatureEnabled(enableRoxOverhaulNav);
  const density = () => prefs().density;
  const iconSet = () => prefs().iconSet;
  const leftSpec = () => getLeftDensity(density());
  const timeTrackingFlag = useFeatureFlag(enableTimeTracking);
  const analytics = useAnalytics();
  const layout = useSplitLayout();
  const unread = useNavigationUnread();
  const [calendarPreferences] = useCalendarPreferences();
  const extensionHost = useOptionalExtensionHost();
  const surfacesFlag = useFeatureFlag(enableExtensionSurfacesV2);
  const railExtensionPanels = () =>
    (extensionHost?.registries.rows('panel') ?? []).filter(
      (row) => row.contribution.placement === 'rail'
    );
  // With surfaces v2 the host fixes the zone: order by key, at most four,
  // the rest in the zone's own menu so they never push nav items into More.
  const extensionZone = createMemo(() =>
    surfacesFlag().enabled
      ? railExtensionZone(railExtensionPanels())
      : { rail: railExtensionPanels(), overflow: [] }
  );

  // The nav and the spacer under More share the rail's free height: the
  // spacer (flex-basis 0) only takes what the nav leaves, and an overflowing
  // nav shrinks to what is left. Their sum is the room for nav buttons however
  // many are shown, so re-measure when either resizes (window height, footer
  // buttons appearing). Buttons past what fits go to the More menu.
  let nav: HTMLElement | undefined;
  let spacer: HTMLDivElement | undefined;
  const [fitCount, setFitCount] = createSignal(Number.POSITIVE_INFINITY);
  createResizeObserver(
    () => [nav, spacer],
    () => {
      if (!nav || !spacer) return;
      const room =
        nav.getBoundingClientRect().height +
        spacer.getBoundingClientRect().height;
      setFitCount(railNavFitCount(room));
    }
  );
  // Memoized so a fit change only re-slices: Home is rebuilt on every call,
  // and a new object would remount its button.
  const navItems = createMemo(() => visibleNavItems(gates()));
  const railItems = () => navItems().slice(0, fitCount());
  const overflowItems = () => navItems().slice(fitCount());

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

      <nav
        ref={nav}
        {...appNavigationAttribute}
        class="min-h-0 w-full overflow-y-auto pt-3"
      >
        <ul
          class="flex w-full flex-col items-center"
          style={overhaul() ? { gap: `${leftSpec().gap}px` } : { gap: '4px' }}
        >
          <For each={railItems()}>
            {(item) => (
              <li class="flex w-full justify-center">
                <Switch
                  fallback={
                    <ListNav
                      item={item}
                      unread={unread.has(item.id)}
                      unreadCount={unread.count(item.id)}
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
                          unread={unread.has(item.id)}
                          unreadCount={unread.count(item.id)}
                          placement="left"
                          density={density()}
                          iconSet={iconSet()}
                          overhaul={overhaul()}
                        />
                      }
                    >
                      <ChannelsListNav
                        item={item}
                        unread={unread.has(item.id)}
                        unreadCount={unread.count(item.id)}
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

      <MoreMenu gates={gates()} overflowItems={overflowItems()} />

      <Show when={railExtensionPanels().length > 0}>
        <ul
          class="flex shrink-0 flex-col items-center gap-1 pt-1"
          data-sidebar-extension-rail
        >
          <For each={extensionZone().rail}>
            {(row) => <ExtensionRailButton row={row} />}
          </For>
          <Show when={extensionZone().overflow.length > 0}>
            <ExtensionRailOverflow rows={extensionZone().overflow} />
          </Show>
        </ul>
      </Show>

      <div ref={spacer} class="min-h-0 flex-1" />

      <ReturnToCallButton />
      <Show when={timeTrackingFlag().enabled}>
        <Suspense fallback={null}>
          <RunningTimerRail />
        </Suspense>
      </Show>
      <FooterActions />
    </div>
  );
};
