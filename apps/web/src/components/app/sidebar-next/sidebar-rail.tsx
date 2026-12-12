import { useCalendarPreferences } from '@app/features/calendar/utils/preferences';
import { useHasActiveChannelsCall } from '@app/features/channels-view/use-has-active-call';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { useOptionalExtensionHost } from '@app/lib/extension-host/context/extension-host-context';
import { openExtensionPanel } from '@app/lib/extension-host/extension-host';
import { t } from '@app/lib/i18n';
import { globalSplitManager } from '@app/signal/splitLayout';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { enableTimeTracking } from '@core/constant/featureFlags';
import {
  appNavigationAttribute,
  hotkeyScopeNeutralAttribute,
} from '@core/dom-selectors';
import { lazyNamed } from '@core/util/lazyNamed';
import FolderIcon from '@icon/system/regular/folder.svg';
import GaugeIcon from '@icon/system/regular/gauge.svg';
import GitForkIcon from '@icon/system/regular/git-fork.svg';
import GitPullRequestIcon from '@icon/system/regular/git-pull-request.svg';
import KanbanIcon from '@icon/system/regular/kanban.svg';
import MagnifyingGlassIcon from '@icon/system/regular/magnifying-glass.svg';
import PulseIcon from '@icon/system/regular/pulse.svg';
import PuzzlePieceIcon from '@icon/system/regular/puzzle-piece.svg';
import StackIcon from '@icon/system/regular/stack.svg';
import TreeStructureIcon from '@icon/system/regular/tree-structure.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import { createResizeObserver } from '@solid-primitives/resize-observer';
import { Button, cn } from '@ui';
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
import { FooterActions } from './footer-actions';
import { ListNav, type ListNavProps } from './list-nav';
import { MoreMenu } from './more-menu';
import type { NavIcon } from './nav-glyph';
import { visibleNavItems } from './nav-items';
import { useNextMeetingBadge } from './queries/use-next-meeting-badge';
import { railNavFitCount } from './rail-fit';
import { ReturnToCallButton } from './return-to-call-button';
import { SearchRailButton } from './search-bar-button';
import { useNavItemGates } from './use-nav-item-gates';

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

const RAIL_EXTENSION_ICONS: Record<string, NavIcon> = {
  activity: PulseIcon,
  'git-fork': GitForkIcon,
  layers: StackIcon,
  'package-search': MagnifyingGlassIcon,
  kanban: KanbanIcon,
  'git-pull-request': GitPullRequestIcon,
  folder: FolderIcon,
  gauge: GaugeIcon,
  users: UsersIcon,
  'folder-tree': TreeStructureIcon,
};

function railExtensionIcon(name: string | undefined): NavIcon {
  return (name && RAIL_EXTENSION_ICONS[name]) || PuzzlePieceIcon;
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
  const timeTrackingFlag = useFeatureFlag(enableTimeTracking);
  const analytics = useAnalytics();
  const layout = useSplitLayout();
  const unread = useNavigationUnread();
  const [calendarPreferences] = useCalendarPreferences();
  const extensionHost = useOptionalExtensionHost();
  const railExtensionPanels = () =>
    (extensionHost?.registries.rows('panel') ?? []).filter(
      (row) => row.contribution.placement === 'rail'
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
      class="relative flex h-full w-14 shrink-0 flex-col items-center gap-1 overflow-hidden bg-page px-2 pb-3 pt-2"
    >
      <SidebarRailCreateButton />
      <SearchRailButton />

      <nav
        ref={nav}
        {...appNavigationAttribute}
        class="min-h-0 overflow-y-auto pt-4"
      >
        <ul class="flex flex-col items-center gap-1">
          <For each={railItems()}>
            {(item) => (
              <li class="flex">
                <Switch
                  fallback={
                    <ListNav
                      item={item}
                      unread={unread.has(item.id)}
                      unreadCount={unread.count(item.id)}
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
                        />
                      }
                    >
                      <ChannelsListNav
                        item={item}
                        unread={unread.has(item.id)}
                        unreadCount={unread.count(item.id)}
                      />
                    </Suspense>
                  </Match>
                  <Match
                    when={
                      item.id === 'calendar' &&
                      calendarPreferences.showNextMeetingBadge
                    }
                  >
                    <Suspense fallback={<ListNav item={item} />}>
                      <CalendarListNav item={item} />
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
          <For each={railExtensionPanels()}>
            {(row) => {
              const title = () =>
                t(
                  `${row.namespace}.${row.contribution.titleKey}` as Parameters<
                    typeof t
                  >[0]
                );
              const isActive = () => {
                const active = globalSplitManager()?.activeSplit()?.content();
                return (
                  active?.type === 'component' &&
                  active.id === 'extension-view' &&
                  active.params?.extension === row.packageId &&
                  active.params?.view === row.contribution.id
                );
              };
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
                    data-sidebar-extension-item={row.key}
                    onClick={() => {
                      openExtensionPanel(row.packageId, row.contribution.id);
                      globalSplitManager()?.returnFocus();
                    }}
                  >
                    <Dynamic
                      component={railExtensionIcon(row.contribution.icon)}
                      aria-hidden="true"
                      class="size-5"
                    />
                  </Button>
                </li>
              );
            }}
          </For>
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
