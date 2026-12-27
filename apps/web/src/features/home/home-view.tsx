import { useViewShell } from '@app/components/view-shell';
import { SidebarCreateHeader } from '@app/components/view-shell/SidebarCreateButton';
import { useInlinePreviewLayout } from '@app/components/view-shell/use-inline-preview-layout';
import {
  createPersistedComposerDraft,
  HOME_CONVERSATION_DRAFT_KEY,
} from '@app/features/agents-view/primitives/composer-draft';
import { createAgentRosterSource } from '@app/features/agents-view/queries/agent-roster-source';
import { startPendingSession } from '@app/features/block-agent/context/pending-session';
import { calendarSearch } from '@app/features/calendar-view/calendar-url';
import { FeedDockPanel } from '@app/features/feed/FeedDockPanel';
import { QUERY_FILTERS_BASE } from '@app/features/next-soup/filters/query-filters';
import { ViewTour } from '@app/features/tours/ViewTour';
import { AdditiveSlot } from '@app/lib/extension-host/views/extension-slot';
import { interfaceLanguage } from '@app/lib/i18n';
import {
  createSearchParams,
  SplitRouter,
  useNavigate,
} from '@app/lib/split-router';
import { TraceFlow } from '@app/observability/flow';
import { feedRoute, homeCalendarRoute } from '@app/routes/routes';
import { globalSplitManager } from '@app/signal/splitLayout';
import { DebugSuspense } from '@channel/DebugSuspense';
import { navigateToSidebarView } from '@components/app/app-sidebar/sidebar';
import { useGlobalBlockOrchestrator } from '@components/app/GlobalAppState';
import { PreviewFrame, PreviewPanel } from '@components/app/PreviewPanel';
import type { PreviewSelection } from '@components/app/previewTarget';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useSplitPanelOrThrow } from '@components/app/split-layout/layoutUtils';
import { SplitPanel } from '@components/app/split-panel';
import { StaticMarkdownContext } from '@core/component/LexicalMarkdown/component/core/StaticMarkdown';
import {
  enableRoxOverhaulHomeBento,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { useUserId } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import { lazyNamed } from '@core/util/lazyNamed';
import { ListEntityMetadataQueryProvider } from '@entity';
import {
  type SoupItemsQueryArgs,
  useSoupItemsQuery,
} from '@queries/soup/items';
import { Skeleton } from '@ui';
import { formatDistanceToNowStrict } from 'date-fns';
import { createMemo, For, onMount, Show, Suspense } from 'solid-js';
import { HomeBentoView } from './bento/HomeBentoView';
import type { RecentSessionItem } from './bento/widgets/AskRoxAndSessionsRow';
import type { DenseWidgetItem } from './bento/widgets/OperationalWidgets';
import { HomeChatStart } from './components/HomeChatStart';
import { HomeList } from './components/HomeList';
import { HomeListLayout } from './components/HomeListLayout';
import { HomeListSkeleton } from './components/HomeListSkeleton';
import { HomeReturnBreadcrumb } from './components/HomeReturnBreadcrumb';
import { HomeSetupPromotion } from './components/HomeSetupPromotion';
import { HomeTabs } from './components/HomeTabs';
import { HomeViewLayout } from './components/HomeViewLayout';
import { type AgentSetup, createAgentSetup } from './create-agent-setup';
import {
  type HomePreviewOptions,
  HomeViewProvider,
  useHomeView,
} from './home-view-context';
import { homeTour } from './tour';
import type { HomeViewStateOptions } from './types';

const AgentSetupDialog = lazyNamed(
  () => import('./components/AgentSetupDialog'),
  'AgentSetupDialog'
);

const HomeProjectPreview = lazyNamed(
  () => import('./components/HomeProjectPreview'),
  'HomeProjectPreview'
);

// The calendar grid (FullCalendar) only loads once Home's calendar route opens.
const CalendarView = lazyNamed(
  () => import('@app/features/calendar-view/calendar-view'),
  'CalendarView'
);

export type HomeViewProps = {
  /** Explicit navigation state. When present, it wins over entry restoration. */
  initialState?: HomeViewStateOptions;
};

function HomeFallback() {
  const { state } = useHomeView();
  return (
    <div class="mt-3 min-h-0 min-w-0 flex-1 overflow-hidden touch:mt-0 touch:pt-(--mobile-content-inset-top)">
      <HomeListSkeleton
        grouped={state.groupBy === 'date' && !state.search.trim()}
      />
    </div>
  );
}

function HomeListPane(props: {
  setup: AgentSetup;
  hasPreview: boolean;
  onPreviewEntityChange: (
    entity: PreviewSelection | undefined,
    options?: HomePreviewOptions
  ) => void;
  onNewChat: () => void;
}) {
  const shell = useViewShell();
  const showContent = () => {
    if (shell.aside.isOverlay()) shell.aside.collapse();
  };

  return (
    <HomeListLayout
      tabs={
        <Suspense fallback={<HomeTabsSkeleton />}>
          <HomeTabs />
        </Suspense>
      }
      onNewChat={() => {
        props.onNewChat();
        showContent();
      }}
      footer={
        <>
          <AdditiveSlot slot="home-section" props={{}} />
          <HomeSetupPromotion
            class="px-(--sidebar-gutter) py-2"
            status={props.setup.status()}
            onOpen={() => props.setup.show(true)}
          />
        </>
      }
    >
      <ViewTour tour={homeTour} />
      <Suspense fallback={<HomeFallback />}>
        <TraceFlow name="home.list">
          <HomeList
            hasPreview={props.hasPreview}
            onPreviewEntityChange={props.onPreviewEntityChange}
            onPreviewActivate={showContent}
          />
        </TraceFlow>
      </Suspense>
    </HomeListLayout>
  );
}

function HomeViewRoot() {
  const setup = createAgentSetup();
  const inlinePreviewLayout = useInlinePreviewLayout();
  const panel = useSplitPanelOrThrow();
  const { previewTarget, calendarOpen, openPreview, closePreview } =
    useHomeView();

  const newChat = closePreview;
  const onPreviewEntityChange = (
    entity: PreviewSelection | undefined,
    options?: HomePreviewOptions
  ) => {
    if (entity) openPreview(entity, options);
    else closePreview();
  };

  // The touch nav item calls this "Notifications".
  onMount(() =>
    panel.handle.setDisplayName(
      isTouchDevice()
        ? interfaceLanguage() === 'en'
          ? 'Notifications'
          : 'Уведомления'
        : interfaceLanguage() === 'en'
          ? 'Home'
          : 'Главная'
    )
  );

  return (
    <ListEntityMetadataQueryProvider>
      <StaticMarkdownContext>
        <SplitPanel.Root>
          <SplitPanel.Body>
            <HomeViewLayout
              inlinePreview={inlinePreviewLayout()}
              list={
                <Suspense fallback={<HomeListPaneSkeleton />}>
                  <HomeListPane
                    setup={setup}
                    hasPreview={previewTarget() !== undefined || calendarOpen()}
                    onPreviewEntityChange={onPreviewEntityChange}
                    onNewChat={newChat}
                  />
                </Suspense>
              }
            >
              <Suspense fallback={<HomePreviewSkeleton />}>
                <SplitRouter.Outlet
                  fallback={() => (
                    <Show when={isTouchDevice()} fallback={<HomeChatStart />}>
                      <div class="flex min-h-0 flex-1 items-center justify-center px-6 text-center text-ink-muted">
                        {interfaceLanguage() === 'en'
                          ? 'Select a notification to open it here.'
                          : 'Выберите уведомление, чтобы открыть его здесь.'}
                      </div>
                    </Show>
                  )}
                />
              </Suspense>
            </HomeViewLayout>
          </SplitPanel.Body>
        </SplitPanel.Root>
        <Show when={setup.open()}>
          <Suspense>
            <AgentSetupDialog setup={setup} />
          </Suspense>
        </Show>
      </StaticMarkdownContext>
    </ListEntityMetadataQueryProvider>
  );
}

function HomeTabsSkeleton() {
  return (
    <Skeleton.Root
      label={
        interfaceLanguage() === 'en'
          ? 'Loading Home tabs'
          : 'Загрузка вкладок Главной'
      }
      class="flex h-10 min-w-0 flex-1 items-center gap-2"
    >
      <Skeleton.Box radius="full" class="h-8 w-16" />
      <Skeleton.Box radius="full" class="h-8 w-20" />
      <Skeleton.Box radius="full" class="h-8 w-16" />
    </Skeleton.Root>
  );
}

/** The list pane's header and rows, before the pane itself can render. */
function HomeListPaneSkeleton() {
  return (
    <div class="flex size-full min-h-0 flex-col">
      <Show when={!isTouchDevice()}>
        <SidebarCreateHeader
          title={interfaceLanguage() === 'en' ? 'Home' : 'Главная'}
          label={interfaceLanguage() === 'en' ? 'New chat' : 'Новый чат'}
          onCreate={() => {}}
        />
      </Show>
      <div class="mt-3 min-h-0 min-w-0 flex-1 overflow-hidden touch:mt-0 touch:pt-(--mobile-content-inset-top)">
        <HomeListSkeleton grouped />
      </div>
    </div>
  );
}

function HomePreviewSkeleton() {
  return (
    <Skeleton.DocPage
      label={
        interfaceLanguage() === 'en'
          ? 'Loading preview'
          : 'Загрузка предпросмотра'
      }
    />
  );
}

/**
 * Home's frame while sign-in is confirmed: the view's layout, header, and list
 * skeleton. Home's persisted state and list query key on the user, so the view
 * itself waits for identity; the frame keeps the screen from going blank.
 */
export function HomePendingView() {
  const inlinePreviewLayout = useInlinePreviewLayout();
  return (
    <SplitPanel.Root>
      <SplitPanel.Body>
        <HomeViewLayout
          inlinePreview={inlinePreviewLayout()}
          list={<HomeListPaneSkeleton />}
        >
          <div class="size-full" />
        </HomeViewLayout>
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
}

/** The Calendar view aimed at an event, inside Home's inline preview chrome. */
function HomeCalendarRouteContent() {
  const panel = useSplitPanelOrThrow();
  const { closePreview, calendarRefocus } = useHomeView();
  const [search] = createSearchParams(calendarSearch);

  return (
    <div class="flex size-full min-h-0">
      <PreviewFrame
        splitPanelContext={panel}
        headerLeading={<HomeReturnBreadcrumb onReturn={closePreview} />}
        hideHeader={!isTouchDevice()}
        locationKey={() => `${search.eventId}:${search.occurrenceKey}`}
      >
        <CalendarView
          route={homeCalendarRoute}
          refocus={calendarRefocus}
          headerLeading={
            <Show when={!isTouchDevice()}>
              <HomeReturnBreadcrumb onReturn={closePreview} />
            </Show>
          }
        />
      </PreviewFrame>
    </div>
  );
}

export function HomeCalendarRouteView() {
  return (
    <Suspense
      fallback={
        <Skeleton.CalendarGrid
          label={
            interfaceLanguage() === 'en'
              ? 'Loading calendar'
              : 'Загрузка календаря'
          }
          dayCount={isTouchDevice() ? 1 : 7}
        />
      }
    >
      <HomeCalendarRouteContent />
    </Suspense>
  );
}

function HomeDetailRouteContent() {
  const panel = useSplitPanelOrThrow();
  const orchestrator = useGlobalBlockOrchestrator();
  const { previewTarget, previewNavigationRequest, closePreview } =
    useHomeView();

  return (
    <Suspense fallback={<HomePreviewSkeleton />}>
      <Show
        when={previewTarget()?.blockType === 'initiative'}
        fallback={
          <PreviewPanel
            target={previewTarget()}
            navigationRequest={previewNavigationRequest()}
            orchestrator={orchestrator}
            splitPanelContext={panel}
            headerLeading={<HomeReturnBreadcrumb onReturn={closePreview} />}
            onReturnToList={closePreview}
          />
        }
      >
        <HomeProjectPreview />
      </Show>
    </Suspense>
  );
}

export function HomeDetailRouteView() {
  return (
    <Suspense fallback={<HomePreviewSkeleton />}>
      <HomeDetailRouteContent />
    </Suspense>
  );
}

const HOME_BENTO_ITEMS_ARGS: SoupItemsQueryArgs = {
  params: { sort_method: 'updated_at', limit: 30 },
  body: { ...QUERY_FILTERS_BASE },
};

function formatShortAge(value?: string | Date | null): string | undefined {
  if (!value) return undefined;
  const date = typeof value === 'string' ? new Date(value) : value;
  if (Number.isNaN(date.getTime())) return undefined;
  try {
    return formatDistanceToNowStrict(date, { addSuffix: false });
  } catch {
    return undefined;
  }
}

function HomeBentoConnected() {
  const layout = useSplitLayout();
  const navigate = useNavigate();
  const userId = useUserId();
  const roster = createAgentRosterSource();
  const { setDraft } = createPersistedComposerDraft(
    HOME_CONVERSATION_DRAFT_KEY,
    userId
  );
  const recentSoup = useSoupItemsQuery(() => HOME_BENTO_ITEMS_ARGS);

  const openSection = (viewId: string) => {
    navigateToSidebarView({
      viewId,
      shiftKey: false,
      openWithSplit: layout.openWithSplit,
      referredFrom: 'sidebar',
    });
  };

  const openEntity = (type: string, id: string) => {
    const manager = globalSplitManager();
    if (!manager) return;
    if (type === 'chat' || type === 'document' || type === 'database') {
      manager.openWithSplit(
        { type: type === 'database' ? 'document' : type, id } as never,
        { activate: true }
      );
      return;
    }
    if (type === 'channel') {
      openSection('channels');
      return;
    }
    if (type === 'initiative') {
      openSection('tasks');
      return;
    }
    openSection('documents');
  };

  const liveEntities = createMemo(() => recentSoup.data ?? []);

  const recentSessions = createMemo<RecentSessionItem[]>(() =>
    liveEntities()
      .filter((entity) => entity.type === 'chat' && entity.name)
      .slice(0, 7)
      .map((chat) => ({
        id: chat.id,
        name: chat.name ?? 'Без названия',
        model: 'Rox R1 Max',
        updatedLabel: formatShortAge(chat.updatedAt),
      }))
  );

  const driveItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'document' || e.type === 'static_file')
      .slice(0, 5)
      .map((doc) => ({
        id: doc.id,
        label: doc.name || 'Без названия',
        detail: formatShortAge(doc.updatedAt),
        badge: doc.type === 'static_file' ? 'Файл' : 'Док',
        onClick: () => openEntity(doc.type, doc.id),
      }))
  );

  const chatItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'channel')
      .slice(0, 5)
      .map((ch) => ({
        id: ch.id,
        label: ch.name || 'Канал',
        detail: formatShortAge(ch.updatedAt),
        onClick: () => openEntity('channel', ch.id),
      }))
  );

  const taskItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'initiative' || e.type === 'reminder')
      .slice(0, 5)
      .map((task) => ({
        id: task.id,
        label: task.name || 'Задача',
        detail: formatShortAge(task.updatedAt),
        onClick: () => openEntity('initiative', task.id),
      }))
  );

  const pinnedBaseItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'database')
      .slice(0, 5)
      .map((db) => ({
        id: db.id,
        label: db.name || 'База данных',
        detail: formatShortAge(db.updatedAt),
        badge: 'База',
        onClick: () => openEntity('database', db.id),
      }))
  );

  const agentsMailItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'agent_session' || e.type === 'email_thread')
      .slice(0, 5)
      .map((item) => ({
        id: item.id,
        label:
          item.name || (item.type === 'email_thread' ? 'Письмо' : 'Сессия'),
        detail: formatShortAge(item.updatedAt),
        badge: item.type === 'email_thread' ? 'Почта' : 'Агент',
        onClick: () =>
          openSection(item.type === 'email_thread' ? 'inbox' : 'agents'),
      }))
  );

  const crmItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'crm_company' || e.type === 'crm_contact')
      .slice(0, 5)
      .map((item) => ({
        id: item.id,
        label: item.name || 'Контакт',
        detail: formatShortAge(item.updatedAt),
        badge: item.type === 'crm_company' ? 'Компания' : 'Контакт',
        onClick: () => openSection('companies'),
      }))
  );

  const calendarItems = createMemo<DenseWidgetItem[]>(() =>
    liveEntities()
      .filter((e) => e.type === 'calendar_event' || e.type === 'call')
      .slice(0, 5)
      .map((item) => ({
        id: item.id,
        label: item.name || 'Событие',
        detail: formatShortAge(item.updatedAt),
        badge: item.type === 'call' ? 'Звонок' : 'Встреча',
        onClick: () => openSection(item.type === 'call' ? 'calls' : 'calendar'),
      }))
  );

  const activityItems = createMemo(() =>
    liveEntities()
      .filter((e) => Boolean(e.name))
      .slice(0, 8)
      .map((item) => ({
        id: item.id,
        title: item.name ?? 'Без названия',
        type: item.type,
        age: formatShortAge(item.updatedAt) ?? '',
      }))
  );

  const activeAgentsCount = createMemo(
    () =>
      liveEntities().filter((e) => e.type === 'agent_session').length ||
      roster.roster().length
  );

  return (
    <HomeBentoView
      statusMetrics={{
        roxdOnline: true,
        activeAgents: activeAgentsCount(),
        syncLabel: recentSoup.isFetching ? 'Обновление…' : 'Синхронизировано',
      }}
      recentSessions={recentSessions()}
      driveItems={driveItems()}
      chatItems={chatItems()}
      taskItems={taskItems()}
      pinnedBaseItems={pinnedBaseItems()}
      agentsMailItems={agentsMailItems()}
      crmItems={crmItems()}
      calendarItems={calendarItems()}
      onOpenSection={openSection}
      onRunShortcut={(item) => {
        const combo = item.keys.join('');
        if (combo === '⌘J') {
          const el = document.querySelector<HTMLTextAreaElement>(
            '[data-testid="ask-rox-input"]'
          );
          el?.focus();
          return;
        }
        if (combo === '⌘1') openSection('home');
        else if (combo === '⌘2') openSection('documents');
        else if (combo === '⌘3') openSection('channels');
        else if (combo === 'GT') openSection('tasks');
        else if (combo === '⌘K') {
          window.dispatchEvent(
            new KeyboardEvent('keydown', { key: 'k', metaKey: true })
          );
        }
      }}
      onOpenSession={(session) => {
        globalSplitManager()?.openWithSplit(
          { type: 'chat', id: session.id },
          { activate: true }
        );
      }}
      onAskRoxSubmit={(payload) => {
        const fullPrompt = payload.prompt.trim();
        if (!fullPrompt) return;

        const firstAgent = roster.roster()[0];
        if (firstAgent) {
          const id = startPendingSession({
            botId:
              firstAgent.kind === 'saved' ? firstAgent.agent.id : undefined,
            prompt: fullPrompt,
            userId: userId(),
            submitSurface: 'home',
            modelOverride: payload.model,
          });
          globalSplitManager()?.openWithSplit(
            { type: 'chat', id },
            { activate: true }
          );
          return;
        }

        // Preserve user's prompt in the shared Home composer draft when no
        // agent runtime is ready yet instead of discarding it.
        setDraft(fullPrompt);
        openSection('agents');
      }}
      renderActivityDock={() => (
        <Show
          when={activityItems().length > 0}
          fallback={
            <div class="py-3 text-[11px] text-ink-extra-muted">
              Пока нет активности
            </div>
          }
        >
          <div class="flex flex-col divide-y divide-edge-muted/50">
            <For each={activityItems()}>
              {(ev) => (
                <button
                  type="button"
                  onClick={() => openEntity(ev.type, ev.id)}
                  class="flex items-start justify-between gap-2 py-2 text-left transition-colors hover:bg-hover/40"
                >
                  <div class="min-w-0 flex-1 truncate text-[11px] leading-snug text-ink">
                    {ev.title}
                  </div>
                  <span class="shrink-0 text-[10px] tabular-nums text-ink-extra-muted">
                    {ev.age}
                  </span>
                </button>
              )}
            </For>
          </div>
        </Show>
      )}
      renderNewsDock={() => (
        <FeedDockPanel
          onOpenFullFeed={() => {
            fireAndForget(
              navigate({ route: feedRoute, params: {} }),
              'home-open-feed'
            );
          }}
        />
      )}
    />
  );
}

/** Composable heterogeneous Home built on the shared view and Soup primitives. */
export function HomeView(props: HomeViewProps) {
  return (
    <Suspense fallback={<HomePendingView />}>
      <HomeViewProvider initialState={props.initialState}>
        <Show
          when={isFeatureEnabled(enableRoxOverhaulHomeBento)}
          fallback={<HomeViewRoot />}
        >
          <HomeBentoConnected />
        </Show>
      </HomeViewProvider>
    </Suspense>
  );
}
