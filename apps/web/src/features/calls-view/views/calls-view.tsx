import {
  CollectionPanes,
  ViewBreadcrumbs,
  ViewShell,
} from '@app/components/view-shell';
import { MobileListLayout } from '@app/components/view-shell/MobileListLayout';
import { useInlinePreviewLayout } from '@app/components/view-shell/use-inline-preview-layout';
import { useCalendarSources } from '@app/features/calendar/hooks/use-calendar-sources';
import { useCalendarPreferences } from '@app/features/calendar/utils/preferences';
import { runCreateAction } from '@app/features/command/Launcher';
import { ManageMeetingsDialog } from '@app/features/meetings/manage-meetings-dialog';
import { createCallSidebarClock } from '@app/features/meetings/primitives/call-sidebar';
import { useUpcomingCalendarEventsSource } from '@app/features/meetings/queries/upcoming-calendar-events';
import { getViewPreset } from '@app/features/next-soup/sidebar/soup-filter-presets';
import { SoupRowMetadataProvider } from '@app/features/next-soup/soup-view/soup-row-metadata-provider';
import { SoupView } from '@app/features/next-soup/soup-view/soup-view';
import { useSoupView } from '@app/features/next-soup/soup-view/soup-view-context';
import {
  MobileSoupViewTabs,
  useApplyPreset,
} from '@app/features/next-soup/soup-view/soup-view-tabs';
import { callsTour } from '@app/features/next-soup/tour';
import { ViewTour } from '@app/features/tours/ViewTour';
import { TutorialRow } from '@app/features/video-tutorials';
import { formatLocale, t } from '@app/lib/i18n';
import {
  SplitRouter,
  useNavigate,
  usePaneHistory,
  useParams,
} from '@app/lib/split-router';
import { callsCallRoute, callsRoute } from '@app/routes/routes';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { SplitPanel } from '@components/app/split-panel';
import {
  enableRoxOverhaulCalls,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { useUserId } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import { openExternalUrl } from '@core/util/url';
import { Skeleton } from '@ui';
import { createMemo, createSignal, onMount, Show, Suspense } from 'solid-js';
import { match } from 'ts-pattern';
import {
  type CallsQuickActionId,
  CallsQuickActionsPanel,
} from '../components/CallsQuickActionsPanel';
import { CallsEmptyState } from '../components/CallsEmptyState';
import { CallsHeader } from '../components/calls-header';
import { CallsSidebar } from '../components/calls-sidebar';
import {
  type UpcomingMeeting,
  UpcomingMeetingCard,
} from '../components/UpcomingMeetingCard';
import { CALL_AUDIENCES } from '../core/call-filters';

/**
 * Calls list. Desktop navigates and filters from a sidebar; touch keeps the
 * shared soup header with pill tabs.
 */
export function CallsView() {
  const preset = getViewPreset('calls');
  const overhaulEnabled = () => isFeatureEnabled(enableRoxOverhaulCalls);
  const panel = useSplitPanelOrThrow();
  const inlinePreviewLayout = useInlinePreviewLayout();
  onMount(() => panel.handle.updateMeta?.({ splitPanelLayout: 'composable' }));
  const params = useParams<{ callId?: string }>();
  const navigate = useNavigate();
  const history = usePaneHistory();
  const layout = useSplitLayout();
  const view = useSoupView();
  const { applyTabPreset } = useApplyPreset();
  const userId = useUserId();
  const now = createCallSidebarClock();
  const { sourceById } = useCalendarSources();
  const [calendarPreferences] = useCalendarPreferences();
  const hiddenSourceIds = createMemo(
    () => new Set(calendarPreferences.hiddenSourceIds)
  );
  const upcoming = useUpcomingCalendarEventsSource({
    userId,
    sourceById,
    isSourceVisible: (sourceId) => !hiddenSourceIds().has(sourceId),
    now,
  });
  const nextUpcomingEvent = createMemo(
    () => upcoming.events().find((event) => event.isMeeting) ?? null
  );
  const featuredMeeting = createMemo<UpcomingMeeting | null>(() => {
    const event = nextUpcomingEvent();
    if (!event) return null;
    const startMs = Date.parse(
      event.allDay ? `${event.start}T00:00:00` : event.start
    );
    const endMs = Date.parse(
      event.allDay ? `${event.end}T00:00:00` : event.end
    );
    if (!Number.isFinite(startMs) || !Number.isFinite(endMs)) return null;
    const start = new Date(startMs);
    // The last day of an all-day event is the one before its exclusive end.
    const end = new Date(
      event.allDay ? Math.max(startMs, endMs - 1) : endMs
    );
    const isToday = start.toDateString() === now().toDateString();
    const day = new Intl.DateTimeFormat(formatLocale(), {
      weekday: 'short',
      day: 'numeric',
      month: 'short',
    });
    const time = new Intl.DateTimeFormat(
      formatLocale(),
      isToday
        ? { hour: '2-digit', minute: '2-digit' }
        : {
            weekday: 'short',
            day: 'numeric',
            month: 'short',
            hour: '2-digit',
            minute: '2-digit',
          }
    );
    return {
      id: event.id,
      title: event.title || t('callsView.untitledMeeting'),
      when: event.allDay
        ? `${day.formatRange(start, end)}, ${t('callsView.allDay')}`
        : time.formatRange(start, end),
      startsInMinutes: Math.round((startMs - now().getTime()) / 60_000),
      attendeeCount: upcoming.findEvent(event.id)?.attendees.length,
      joinable: Boolean(event.url),
    };
  });
  const openCalendar = () =>
    navigateToSidebarView({
      viewId: 'calendar',
      shiftKey: false,
      openWithSplit: layout.openWithSplit,
      referredFrom: 'sidebar',
    });
  const [managingLinks, setManagingLinks] = createSignal(false);
  const handleQuickAction = (actionId: CallsQuickActionId) =>
    match(actionId)
      .with('new-meeting', () => {
        runCreateAction('call');
      })
      .with('schedule', openCalendar)
      .with('call-links', () => {
        setManagingLinks(true);
      })
      .with('missed', () => {
        openList();
        applyTabPreset('calls', 'missed');
      })
      .exhaustive();
  const handleJoinMeeting = (meeting: UpcomingMeeting) => {
    const url = upcoming.events().find((event) => event.id === meeting.id)?.url;
    if (url) openExternalUrl(url);
  };
  const openList = () => {
    if (!params.callId) return;
    const snapshot = history();
    if (snapshot) {
      for (let index = snapshot.index - 1; index >= 0; index--) {
        const matches = snapshot.entries[index].location.route.matches;
        if (!matches.some((match) => match.id === callsRoute.id)) break;
        if (matches.at(-1)?.id === callsRoute.id) {
          fireAndForget(navigate(index - snapshot.index), 'calls-view');
          return;
        }
      }
    }
    fireAndForget(navigate({ route: callsRoute, params: {} }), 'calls-view');
  };
  const activeFilterNames = () => {
    const names: string[] = CALL_AUDIENCES.filter((audience) =>
      view.soup.predicates.isActive(audience.id)
    ).map((audience) => audience.label);
    if (view.queryFilters.state.include.callChannelId?.length) {
      names.push(t('callsView.filterChannel'));
    }
    if (view.tagFilter.activeIds().length > 0) {
      names.push(t('callsView.filterTags'));
    }
    return names;
  };
  const list = () => (
    <SoupView
      viewName="Calls"
      initialFilters={preset?.filters}
      initialClientFilters={preset?.clientFilters}
      initialGroupBy={preset?.groupBy}
      tour={<ViewTour tour={callsTour} />}
      emptyState={(state) => (
        <CallsEmptyState
          tab={view.activeTab()}
          query={view.searchText()}
          filtered={state.filtered}
          filterNames={activeFilterNames()}
          onClearFilters={state.clearFilters}
          onClearSearch={() => view.setSearchText('')}
          onShowAll={() => {
            // Filters carry over between tabs, so drop them first.
            state.clearFilters();
            view.setSearchText('');
            applyTabPreset('calls', 'all');
          }}
        />
      )}
      header={
        isTouchDevice() ? (
          false
        ) : (
          <Suspense fallback={null}>
            <CallsHeader />
          </Suspense>
        )
      }
      onOpenEntity={(entity, event) => {
        if (
          !isTouchDevice() ||
          !inlinePreviewLayout() ||
          entity.type !== 'call' ||
          event?.shiftKey ||
          event?.metaKey ||
          event?.ctrlKey ||
          event?.altKey
        )
          return false;
        fireAndForget(
          navigate({ route: callsCallRoute, params: { callId: entity.id } }),
          'calls-view'
        );
        return true;
      }}
      listStart={
        <>
          <Show when={overhaulEnabled()}>
            <div
              data-calls-overhaul="true"
              class="grid grid-cols-1 gap-3 px-3 pt-3 pb-2 sm:px-4 lg:grid-cols-12"
            >
              <div class="lg:col-span-5">
                <CallsQuickActionsPanel onAction={handleQuickAction} />
              </div>
              <div class="lg:col-span-7">
                <UpcomingMeetingCard
                  meeting={featuredMeeting()}
                  loading={upcoming.loading()}
                  failed={Boolean(upcoming.error())}
                  onJoin={handleJoinMeeting}
                  onOpenCalendar={openCalendar}
                />
              </div>
            </div>
          </Show>
          <TutorialRow tutorial="calls" />
        </>
      }
      renderContent={(rows) => (
        <CollectionPanes
          hasDetail={!!params.callId}
          returnToList={openList}
          list={
            <MobileListLayout header={<MobileSoupViewTabs />}>
              {rows()}
            </MobileListLayout>
          }
        >
          <SplitRouter.Outlet />
        </CollectionPanes>
      )}
    />
  );

  return (
    <ViewBreadcrumbs.Root
      value={params.callId ? `call:${params.callId}` : 'calls-view'}
      onChange={(value) => {
        if (value === 'calls-view') openList();
      }}
    >
      <ViewBreadcrumbs.Item
        value="calls-view"
        order={0}
        metadata={{ type: 'calls' }}
      >
        {(item) => (
          <ViewBreadcrumbs.ReturnButton
            isActive={item.isActive()}
            onClick={item.onSelect}
            tooltip={t('callsView.title')}
          >
            {t('callsView.title')}
          </ViewBreadcrumbs.ReturnButton>
        )}
      </ViewBreadcrumbs.Item>
      <SplitPanel.Root>
        <SplitPanel.Body>
          <ViewShell.Root
            contentLayout="collection"
            asidePreferenceKey="calls"
            resizable
            aside={{ preserveDuringResize: false }}
          >
            <ViewShell.Aside>
              <Suspense
                fallback={
                  <Skeleton.List
                    label={t('callsView.loading')}
                    count={8}
                    class="gap-(--sidebar-row-gap) px-(--sidebar-gutter) pt-12"
                  />
                }
              >
                <SoupRowMetadataProvider>
                  <CallsSidebar onNavigate={openList} />
                </SoupRowMetadataProvider>
              </Suspense>
            </ViewShell.Aside>
            {list()}
          </ViewShell.Root>
        </SplitPanel.Body>
      </SplitPanel.Root>
      <Show when={managingLinks()}>
        <Suspense fallback={null}>
          <ManageMeetingsDialog onClose={() => setManagingLinks(false)} />
        </Suspense>
      </Show>
    </ViewBreadcrumbs.Root>
  );
}
