import {
  isAgentsWorkspaceRoute,
  parseAgentsRoute,
} from '@app/features/agents-view/core/route';
import { NextMeetingBadgePill } from '@app/features/meetings/components/next-meeting-badge-pill';
import { unreadLabel } from '@app/features/notifications-inbox/core/inbox-unread';
import { useAnalytics } from '@app/lib/analytics/analytics-context';
import { t } from '@app/lib/i18n';
import { useSplitRouter } from '@app/lib/split-router';
import { globalSplitManager } from '@app/signal/splitLayout';
import { isGoToLeaderActive } from '@components/app/app-sidebar/go-to-leader';
import {
  navigateToSidebarView,
  SidebarOpenInSplitMenu,
  sidebarContent,
} from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { MenuItem, MenuSeparator } from '@core/component/ContextMenu';
import { RoxLiveMark } from '@core/component/RoxLiveMark';
import { TOKENS } from '@core/hotkey/tokens';
import { roxOverview } from '@core/rox-activity';
import { roxStageLabel } from '@core/rox-activity/label';
import { fireAndForget } from '@core/util/fireAndForget';
import PhoneCallIcon from '@icon/system/fill/phone-call-fill.svg';
import { Button, cn, Hotkey } from '@ui';
import { createMemo, Show } from 'solid-js';
import { unreadDescription } from '../unread-description';
import { getLeftDensity, getTopDensity } from './density-config';
import { NavGlyph } from './nav-glyph';
import type { SidebarNextNavItem } from './nav-items';
import { SidebarUnreadDot } from './unread-dot';
import {
  type SidebarDensity,
  type SidebarIconSet,
  type SidebarPosition,
  useSidebarPrefs,
} from './use-sidebar-prefs';

async function returnAfter(cancelled: Promise<unknown>, then: () => void) {
  await cancelled;
  then();
}

export type ListNavProps = {
  item: SidebarNextNavItem;
  unread?: boolean;
  /** How many unread notifications the section holds, shown in place of the dot. */
  unreadCount?: number;
  activeCall?: boolean;
  /** A short status pill under the glyph, e.g. `Now` or `12m`. */
  badge?: string;
  onContextMenuOpenChange?: (open: boolean) => void;
  /** Placement context: left rail or top bar. */
  placement?: SidebarPosition;
  /** Density preset override (falls back to sidebar prefs). */
  density?: SidebarDensity;
  /** Icon family override (falls back to sidebar prefs). */
  iconSet?: SidebarIconSet;
  /** Whether Rox UI overhaul styling is active. */
  overhaul?: boolean;
};

/**
 * A SidebarRail / TopNavBar nav button: an icon (and optional density-scaled
 * label) `@ui` Button, plus the behaviour behind it — active detection,
 * navigation, shift-click into a new split, the open-in-split context menu.
 *
 * After `g` is pressed, a small badge in the corner shows the destination key,
 * as the legacy sidebar did.
 */
export const ListNav = (props: ListNavProps) => {
  const { prefs, hideSidebarItem } = useSidebarPrefs();
  const analytics = useAnalytics();
  const layout = useSplitLayout();
  const router = useSplitRouter();

  const placement = () => props.placement ?? 'left';
  const isTop = () => placement() === 'top';
  const density = () => props.density ?? prefs().density;
  const iconSet = () => props.iconSet ?? prefs().iconSet;
  const showOverhaul = () => props.overhaul ?? true;
  const leftSpec = () => getLeftDensity(density());
  const topSpec = () => getTopDensity(density());
  const iconSize = () =>
    showOverhaul() ? (isTop() ? topSpec().icon : leftSpec().icon) : undefined;
  const showLabel = () =>
    showOverhaul()
      ? isTop()
        ? topSpec().showLabel
        : leftSpec().showLabel
      : false;
  const activity = createMemo(() => {
    if (props.item.id === 'home') return roxOverview();
    if (props.item.id !== 'agents') return;
    const pane = globalSplitManager()?.activeSplit()?.content();
    const conversation =
      pane?.type === 'component'
        ? parseAgentsRoute(pane.id)?.conversation
        : undefined;
    const session =
      pane?.type === 'agent'
        ? pane.id
        : conversation?.type === 'agent_session'
          ? conversation.id
          : undefined;
    if (!session) return;
    const view = roxOverview(session);
    if (view.selected) return { ...view, stage: view.selected };
  });
  const status = () => {
    const view = activity();
    if (!view) return;
    const stage = roxStageLabel(view.stage);
    if (
      props.item.id !== 'home' ||
      view.active + view.approvals + view.errors + view.queued < 2
    )
      return stage;
    return t('nav.roxCounts', {
      stage,
      active: view.active,
      approvals: view.approvals,
      errors: view.errors,
      queued: view.queued,
    });
  };
  const tooltip = () => {
    const action = t('nav.goTo', { label: props.item.label });
    const stage = status();
    return stage ? t('nav.roxNav', { action, stage }) : action;
  };

  const labelSize = () =>
    isTop() ? topSpec().labelSize : leftSpec().labelSize;

  const content = () => sidebarContent(props.item.id, props.item.params);
  const preload = () => layout.preloadContent(content());

  // Split content mirrors the router's current entry, including the owning
  // workspace for nested details. Never infer selection from the multi-pane URL.
  const isActive = () => {
    const activeContent = globalSplitManager()?.activeSplit()?.content();
    if (!activeContent) return false;
    const expected = content();
    if (
      props.item.id === 'agents' &&
      activeContent.type === 'component' &&
      isAgentsWorkspaceRoute(activeContent.id)
    )
      return true;
    return (
      activeContent.type === expected.type && activeContent.id === expected.id
    );
  };

  const navigate = (event: MouseEvent) => {
    // The row acts on mousedown to beat the focus change, so suppress the
    // default selection/focus behaviour.
    event.preventDefault();
    analytics.track('sidebar_click', { view: props.item.id });

    const split = globalSplitManager()?.activeSplit();
    const selected = isActive();
    // Whether this press interrupts a navigation; then it only cancels it.
    let interrupts = false;
    let cancelled: unknown;
    if (!event.shiftKey) {
      const pane = router.panes().find((pane) => pane.toString() === split?.id);
      interrupts = pane !== undefined && router.pending(pane) !== undefined;
      // A later ordinary press also supersedes a pending Shift-open from this
      // pane. Cancelling preserves the current entry and split-owned state.
      if (pane) cancelled = router.cancelNavigation(pane);
    }
    if (!selected || event.shiftKey) {
      navigateToSidebarView({
        viewId: props.item.id,
        params: props.item.params,
        shiftKey: event.shiftKey,
        openWithSplit: layout.openWithSplit,
        referredFrom: 'sidebar',
      });
    } else if (split && !interrupts) {
      // A second press on the shown view leaves its open item for its list,
      // as the item's Back does; at the list it changes nothing. A deferred
      // cancel would abort the return, so it goes once the cancel has run.
      const returnToList = () =>
        globalSplitManager()?.listReturns.returnToList(split.id);
      if (cancelled instanceof Promise) {
        fireAndForget(returnAfter(cancelled, returnToList), 'sidebar-nav');
        cancelled = undefined;
      } else returnToList();
    }
    fireAndForget(cancelled, 'sidebar-nav');
    globalSplitManager()?.returnFocus();
  };

  // A primary press navigates on mousedown. The click that follows is a no-op,
  // but a click with no preceding mousedown still has to navigate: keyboard
  // activation (`detail` is 0 for those), or a trackpad tap whose mousedown
  // never reached us.
  let pressHandled = false;
  const onMouseDown = (event: MouseEvent) => {
    if (event.button !== 0) return;
    pressHandled = true;
    navigate(event);
  };
  const onClick = (event: MouseEvent) => {
    const handled = pressHandled;
    pressHandled = false;
    if (event.button !== 0) return;
    if (handled && event.detail !== 0) return;
    navigate(event);
  };

  return (
    <SidebarOpenInSplitMenu
      content={content}
      onOpenChange={props.onContextMenuOpenChange}
      // The trigger defaults to `w-full h-7`, which clips the button.
      triggerClass={isTop() ? 'w-auto h-auto' : 'w-full h-auto'}
      additionalActions={
        <>
          <MenuSeparator />
          <MenuItem
            text={t('nav.hideFromSidebar')}
            onClick={() => hideSidebarItem(props.item.id)}
          />
        </>
      }
    >
      <Button
        aria-label={props.item.label}
        variant="ghost"
        size="icon-md"
        style={
          showOverhaul()
            ? isTop()
              ? {
                  height: `${Math.max(28, topSpec().height - 10)}px`,
                  'padding-left': `${topSpec().paddingX}px`,
                  'padding-right': `${topSpec().paddingX}px`,
                  gap: `${topSpec().gap}px`,
                }
              : {
                  width: `${Math.max(leftSpec().itemSize, leftSpec().width - 10)}px`,
                  'min-height': `${leftSpec().itemSize}px`,
                  gap: `${leftSpec().labelGap}px`,
                }
            : undefined
        }
        class={cn(
          'relative cursor-default rounded-xl',
          showOverhaul()
            ? [
                'transition-transform duration-150 ease-[cubic-bezier(0.34,1.56,0.64,1)]',
                'active:scale-[0.92] motion-reduce:transition-none motion-reduce:active:scale-100',
                isTop()
                  ? topSpec().layout === 'stack'
                    ? 'flex-col w-auto py-1'
                    : 'flex-row w-auto'
                  : 'flex-col w-full p-0.5',
                isActive()
                  ? 'bg-[var(--color-rail-active)] text-[var(--color-rail-active-ink)]'
                  : 'text-[var(--color-rail-ink-muted)] hover:bg-[var(--color-rail-hover)] hover:text-[var(--color-rail-ink)]',
              ]
            : ['size-10', isActive() && 'bg-hover text-ink']
        )}
        aria-description={
          [
            status(),
            props.unread &&
              (unreadDescription(props.unreadCount) ?? t('nav.unreadItems')),
            props.activeCall && t('nav.activeCall'),
            props.badge && t('nav.nextMeeting', { time: props.badge }),
          ]
            .filter(Boolean)
            .join('. ') || undefined
        }
        tooltip={{
          content: tooltip(),
          placement: isTop() ? 'bottom' : 'right',
          hotkey: props.item.hotkeyToken
            ? [TOKENS.sidebar.goToLeader, props.item.hotkeyToken]
            : undefined,
        }}
        draggable={false}
        aria-current={isActive() ? 'page' : undefined}
        // An attribute rather than a class-only state, so the styling can be
        // retargeted from CSS and tests can select the active item.
        data-active={isActive() ? '' : undefined}
        data-sidebar-next-item={props.item.id}
        data-nav-placement={placement()}
        data-nav-density={density()}
        data-unread={props.unread ? '' : undefined}
        data-unread-count={unreadLabel(props.unreadCount)}
        data-active-call={props.activeCall ? '' : undefined}
        data-badge={props.badge}
        onMouseEnter={preload}
        onFocus={preload}
        onMouseDown={onMouseDown}
        onClick={onClick}
      >
        <Show
          when={activity()}
          fallback={
            <NavGlyph
              icon={props.item.icon}
              iconActive={props.item.iconActive}
              filled={isActive()}
              itemId={props.item.id}
              iconSet={iconSet()}
              size={iconSize()}
              class="size-5"
            />
          }
        >
          {(view) => (
            <RoxLiveMark
              stage={view().stage}
              size={Math.max(24, iconSize() ?? 20)}
            />
          )}
        </Show>
        <Show when={showLabel()}>
          <span
            aria-hidden="true"
            class={cn(
              // The label clips its overflow, so it must keep a whole line.
              'pointer-events-none shrink-0 truncate leading-tight font-medium',
              isTop() && topSpec().layout === 'inline'
                ? 'max-w-[7rem]'
                : 'max-w-full text-center'
            )}
            style={{ 'font-size': `${labelSize()}px` }}
          >
            {props.item.label}
          </span>
        </Show>
        <Show
          when={props.activeCall}
          fallback={
            <SidebarUnreadDot
              active={props.unread}
              count={unreadLabel(props.unreadCount)}
            />
          }
        >
          {/* Sits outside the button box: the glyph is inset from the
              corner, so a badge flush to it lands on the icon. The rail's
              horizontal padding absorbs the overhang. */}
          <span
            aria-hidden="true"
            class="pointer-events-none absolute -top-0.5 -right-0.5 flex size-3 items-center justify-center text-accent"
          >
            <PhoneCallIcon class="size-full" />
          </span>
        </Show>
        <Show when={!isGoToLeaderActive() && props.badge}>
          {(badge) => <NextMeetingBadgePill label={badge()} />}
        </Show>
        <Show when={isGoToLeaderActive() && props.item.hotkeyToken}>
          {(token) => (
            <span
              aria-hidden="true"
              data-sidebar-goto-hint
              class="pointer-events-none absolute right-0.5 bottom-0.5 flex size-4 items-center justify-center overflow-hidden rounded-xs bg-page text-xs"
            >
              <span class="flex size-full items-center justify-center rounded-xs border border-accent/30 bg-accent/10 text-accent">
                <Hotkey token={token()} />
              </span>
            </span>
          )}
        </Show>
      </Button>
    </SidebarOpenInSplitMenu>
  );
};
