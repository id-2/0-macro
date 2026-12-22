import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { MacStatusStrip, type MacStatusStripProps } from './MacStatusStrip';
import type { HomeWidgetId, HomeWidgetSpan } from './types';
import {
  HOME_WIDGET_CATALOG,
  HOME_WIDGET_META_MAP,
  useHomeLayout,
} from './use-home-layout';
import {
  type AskRoxSubmitPayload,
  AskRoxWidget,
  type RecentSessionItem,
  RecentSessionsWidget,
} from './widgets/AskRoxAndSessionsRow';
import {
  type ShortcutCheatItem,
  ShortcutsWidget,
  type TeamAnnouncement,
  TeamAnnouncementsWidget,
  type VideoLessonMeta,
  VideoLessonsWidget,
} from './widgets/LearningAndShortcutsRow';
import {
  AgentsMailWidget,
  CrmPipelineWidget,
  type DenseWidgetItem,
  DrivePinnedWidget,
  MyTasksWidget,
  PasswordsQuickWidget,
  PinnedBasesWidget,
  PrReviewsWidget,
  TeamChatsWidget,
  TodayCalendarWidget,
} from './widgets/OperationalWidgets';

const SPAN_CLASS: Record<HomeWidgetSpan, string> = {
  '1/3': 'col-span-1 md:col-span-2',
  '1/2': 'col-span-1 md:col-span-3',
  '2/3': 'col-span-1 md:col-span-4',
  full: 'col-span-1 md:col-span-6',
};

const SPAN_LABEL: Record<HomeWidgetSpan, string> = {
  '1/3': '1/3',
  '1/2': '1/2',
  '2/3': '2/3',
  full: 'Полная',
};

export type HomeBentoViewProps = {
  renderNewsDock?: () => JSX.Element;
  renderActivityDock?: () => JSX.Element;
  statusMetrics?: MacStatusStripProps;
  recentSessions?: RecentSessionItem[];
  driveItems?: DenseWidgetItem[];
  chatItems?: DenseWidgetItem[];
  taskItems?: DenseWidgetItem[];
  agentsMailItems?: DenseWidgetItem[];
  pinnedBaseItems?: DenseWidgetItem[];
  prReviewItems?: DenseWidgetItem[];
  crmItems?: DenseWidgetItem[];
  passwordItems?: DenseWidgetItem[];
  calendarItems?: DenseWidgetItem[];
  onAskRoxSubmit?: (payload: AskRoxSubmitPayload) => void;
  onOpenSession?: (session: RecentSessionItem) => void;
  onOpenLesson?: (lesson: VideoLessonMeta) => void;
  onAddAnnouncementToCalendar?: (announcement: TeamAnnouncement) => void;
  onOpenSection?: (sectionViewId: string) => void;
  onRunShortcut?: (item: ShortcutCheatItem) => void;
};

function DefaultNewsDock() {
  const items = [
    {
      title: 'Вышел Home Bento v4',
      time: 'Сегодня',
      summary:
        'Встроенная строка macOS, компактная типографика −2/−3pt и гибкая сетка.',
    },
    {
      title: 'Rox R1 Max стал моделью по умолчанию',
      time: 'Вчера',
      summary:
        'Быстрее рассуждение и поддержка длинного контекста для @Диск и @Базы.',
    },
    {
      title: 'Обновлён экспорт встреч в календарь',
      time: '2д назад',
      summary:
        'Анонсы команды теперь можно сохранять в один клик в формате .ics.',
    },
  ];
  return (
    <div data-testid="default-news-dock" class="flex flex-col gap-2">
      <For each={items}>
        {(item) => (
          <article class="rounded-lg border border-edge-muted/60 bg-hover/30 p-2.5">
            <div class="flex items-center justify-between gap-2">
              <span class="text-[11px] font-medium text-ink">{item.title}</span>
              <span class="shrink-0 text-[10px] text-ink-extra-muted">
                {item.time}
              </span>
            </div>
            <p class="mt-1 text-[10px] leading-snug text-ink-muted">
              {item.summary}
            </p>
          </article>
        )}
      </For>
    </div>
  );
}

function DefaultActivityDock() {
  const events = [
    { actor: 'Rox R1 Max', action: 'подготовил сводку по PR #412', time: '4м' },
    { actor: 'Анна', action: 'закрепила Q1 Product Spec.pdf', time: '22м' },
    { actor: 'Агент почты', action: 'разобрал 12 входящих писем', time: '1ч' },
    { actor: 'CI Bot', action: 'все проверки прошли успешно', time: '2ч' },
  ];
  return (
    <div
      data-testid="default-activity-dock"
      class="flex flex-col divide-y divide-edge-muted/50"
    >
      <For each={events}>
        {(ev) => (
          <div class="flex items-start justify-between gap-2 py-2">
            <div class="min-w-0 flex-1 text-[11px] leading-snug">
              <span class="font-medium text-ink">{ev.actor}</span>{' '}
              <span class="text-ink-muted">{ev.action}</span>
            </div>
            <span class="shrink-0 text-[10px] tabular-nums text-ink-extra-muted">
              {ev.time}
            </span>
          </div>
        )}
      </For>
    </div>
  );
}

export function HomeBentoView(props: HomeBentoViewProps) {
  const {
    layout,
    visibleWidgets,
    setWidgetSpan,
    toggleWidget,
    reorderWidgets,
    setActiveDockPanel,
    toggleDockPanel,
    resetLayout,
  } = useHomeLayout();

  const [isCustomizing, setIsCustomizing] = createSignal(false);
  const [catalogOpen, setCatalogOpen] = createSignal(false);
  const [draggedId, setDraggedId] = createSignal<HomeWidgetId | null>(null);
  const [dragOverId, setDragOverId] = createSignal<HomeWidgetId | null>(null);

  const activeDock = () => layout().activeDockPanel;
  const dockTitle = () =>
    activeDock() === 'news' ? 'Новостная лента' : 'Активити';
  const visibleWidgetIds = createMemo(() => visibleWidgets().map((w) => w.id));

  const renderWidget = (id: HomeWidgetId) => (
    <Switch>
      <Match when={id === 'mac-status'}>
        <MacStatusStrip {...props.statusMetrics} />
      </Match>
      <Match when={id === 'ask-rox'}>
        <AskRoxWidget onSubmit={props.onAskRoxSubmit} />
      </Match>
      <Match when={id === 'recent-sessions'}>
        <RecentSessionsWidget
          sessions={props.recentSessions}
          onOpenSession={props.onOpenSession}
        />
      </Match>
      <Match when={id === 'shortcuts'}>
        <ShortcutsWidget onRunShortcut={props.onRunShortcut} />
      </Match>
      <Match when={id === 'video-lessons'}>
        <VideoLessonsWidget onOpenLesson={props.onOpenLesson} />
      </Match>
      <Match when={id === 'team-announcements'}>
        <TeamAnnouncementsWidget
          onAddToCalendar={props.onAddAnnouncementToCalendar}
        />
      </Match>
      <Match when={id === 'drive-pinned'}>
        <DrivePinnedWidget
          items={props.driveItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('documents')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'team-chats'}>
        <TeamChatsWidget
          items={props.chatItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('channels')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'my-tasks'}>
        <MyTasksWidget
          items={props.taskItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('tasks')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'agents-mail'}>
        <AgentsMailWidget
          items={props.agentsMailItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('agents')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'pinned-bases'}>
        <PinnedBasesWidget
          items={props.pinnedBaseItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('documents')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'pr-reviews'}>
        <PrReviewsWidget
          items={props.prReviewItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('reviews')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'crm-pipeline'}>
        <CrmPipelineWidget
          items={props.crmItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('companies')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'passwords-quick'}>
        <PasswordsQuickWidget
          items={props.passwordItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('passwords')
              : undefined
          }
        />
      </Match>
      <Match when={id === 'today-calendar'}>
        <TodayCalendarWidget
          items={props.calendarItems}
          onOpen={
            props.onOpenSection
              ? () => props.onOpenSection?.('calendar')
              : undefined
          }
        />
      </Match>
    </Switch>
  );

  const renderDockBody = () => (
    <Show
      when={activeDock() === 'news'}
      fallback={
        props.renderActivityDock ? (
          props.renderActivityDock()
        ) : (
          <DefaultActivityDock />
        )
      }
    >
      {props.renderNewsDock ? props.renderNewsDock() : <DefaultNewsDock />}
    </Show>
  );

  return (
    <div
      data-testid="home-bento-view"
      class="flex size-full min-h-0 min-w-0 bg-panel text-ink"
    >
      <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <header class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-edge-muted/60 px-4 py-2">
          <div class="flex items-center gap-2">
            <h1 class="text-[13px] font-semibold tracking-tight text-ink">
              Главная
            </h1>
            <span class="rounded-md bg-hover/70 px-1.5 py-0.5 text-[10px] font-medium text-ink-muted">
              Bento v4
            </span>
          </div>

          <div class="flex flex-wrap items-center gap-1.5">
            <Show when={layout().showNewsToggle}>
              <button
                type="button"
                aria-pressed={activeDock() === 'news'}
                onClick={() => toggleDockPanel('news')}
                class={`rounded-lg border px-2 py-1 text-[11px] font-medium transition-colors ${
                  activeDock() === 'news'
                    ? 'border-ink/20 bg-ink text-surface'
                    : 'border-edge-muted bg-surface text-ink-muted hover:bg-hover hover:text-ink'
                }`}
              >
                Новостная лента
              </button>
            </Show>

            <Show when={layout().showActivityToggle}>
              <button
                type="button"
                aria-pressed={activeDock() === 'activity'}
                onClick={() => toggleDockPanel('activity')}
                class={`rounded-lg border px-2 py-1 text-[11px] font-medium transition-colors ${
                  activeDock() === 'activity'
                    ? 'border-ink/20 bg-ink text-surface'
                    : 'border-edge-muted bg-surface text-ink-muted hover:bg-hover hover:text-ink'
                }`}
              >
                Активити
              </button>
            </Show>

            <span class="mx-0.5 h-4 w-px bg-edge-muted/70" aria-hidden="true" />

            <button
              type="button"
              aria-pressed={isCustomizing()}
              onClick={() => setIsCustomizing((prev) => !prev)}
              class={`rounded-lg border px-2 py-1 text-[11px] font-medium transition-colors ${
                isCustomizing()
                  ? 'border-sky-500/40 bg-sky-500/12 text-sky-700 dark:text-sky-300'
                  : 'border-edge-muted bg-surface text-ink-muted hover:bg-hover hover:text-ink'
              }`}
            >
              Настроить
            </button>

            <button
              type="button"
              aria-expanded={catalogOpen()}
              onClick={() => setCatalogOpen((prev) => !prev)}
              class="rounded-lg border border-edge-muted bg-surface px-2 py-1 text-[11px] font-medium text-ink transition-colors hover:bg-hover"
            >
              + Виджет
            </button>

            <Show when={isCustomizing()}>
              <button
                type="button"
                onClick={resetLayout}
                class="rounded-lg px-2 py-1 text-[11px] font-medium text-ink-extra-muted transition-colors hover:bg-hover hover:text-ink"
              >
                Сбросить
              </button>
            </Show>
          </div>
        </header>

        <Show when={catalogOpen()}>
          <div
            data-testid="widget-catalog-drawer"
            class="shrink-0 border-b border-edge-muted/60 bg-surface/95 px-4 py-2.5"
          >
            <div class="mb-2 flex items-center justify-between">
              <span class="text-[11px] font-semibold text-ink">
                Каталог виджетов
              </span>
              <button
                type="button"
                onClick={() => setCatalogOpen(false)}
                class="text-[10px] text-ink-muted hover:text-ink"
              >
                Закрыть
              </button>
            </div>
            <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2 lg:grid-cols-3">
              <For each={HOME_WIDGET_CATALOG}>
                {(meta) => {
                  const isEnabled = () =>
                    layout().widgets.find((w) => w.id === meta.id)?.enabled ??
                    false;
                  return (
                    <label class="flex cursor-pointer items-start gap-2 rounded-lg border border-edge-muted/60 px-2 py-1.5 hover:bg-hover/50">
                      <input
                        type="checkbox"
                        checked={isEnabled()}
                        onChange={(e) =>
                          toggleWidget(meta.id, e.currentTarget.checked)
                        }
                        class="mt-0.5 size-3.5 rounded border-edge"
                      />
                      <span class="min-w-0 flex-1">
                        <span class="block truncate text-[11px] font-medium text-ink">
                          {meta.title}
                        </span>
                        <span class="block truncate text-[10px] text-ink-extra-muted">
                          {meta.description}
                        </span>
                      </span>
                    </label>
                  );
                }}
              </For>
            </div>
          </div>
        </Show>

        <main class="min-h-0 flex-1 overflow-y-auto px-4 py-3">
          <div class="mx-auto grid max-w-[1440px] grid-cols-1 items-stretch gap-3 md:grid-cols-6">
            <For each={visibleWidgetIds()}>
              {(id) => {
                const meta = HOME_WIDGET_META_MAP[id];
                const span = createMemo(
                  () =>
                    layout().widgets.find((w) => w.id === id)?.span ??
                    meta.defaultSpan
                );
                const isDraggingOver = () =>
                  dragOverId() === id && draggedId() !== id;
                return (
                  <div
                    data-testid={`bento-slot-${id}`}
                    data-span={span()}
                    draggable={isCustomizing()}
                    onDragStart={(e) => {
                      setDraggedId(id);
                      e.dataTransfer?.setData('text/plain', id);
                    }}
                    onDragOver={(e) => {
                      if (!isCustomizing()) return;
                      e.preventDefault();
                      setDragOverId(id);
                    }}
                    onDragLeave={() => {
                      if (dragOverId() === id) setDragOverId(null);
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      const source =
                        draggedId() ??
                        (e.dataTransfer?.getData('text/plain') as
                          | HomeWidgetId
                          | undefined);
                      if (source && source !== id) {
                        reorderWidgets(source, id);
                      }
                      setDraggedId(null);
                      setDragOverId(null);
                    }}
                    onDragEnd={() => {
                      setDraggedId(null);
                      setDragOverId(null);
                    }}
                    class={`relative flex min-w-0 flex-col transition-all ${SPAN_CLASS[span()]} ${
                      isDraggingOver()
                        ? 'rounded-xl ring-2 ring-sky-500/60'
                        : ''
                    }`}
                  >
                    <Show when={isCustomizing()}>
                      <div class="mb-1 flex flex-wrap items-center justify-between gap-1 rounded-lg border border-dashed border-edge-muted bg-hover/40 px-2 py-1">
                        <span class="cursor-grab text-[10px] font-medium text-ink-muted">
                          ⠿ {meta.title}
                        </span>
                        <div class="flex items-center gap-1">
                          <For each={meta.allowedSpans}>
                            {(spanOption) => (
                              <button
                                type="button"
                                onClick={() => setWidgetSpan(id, spanOption)}
                                class={`rounded px-1.5 py-0.5 text-[9px] font-medium transition-colors ${
                                  span() === spanOption
                                    ? 'bg-ink text-surface'
                                    : 'bg-surface text-ink-muted hover:text-ink'
                                }`}
                              >
                                {SPAN_LABEL[spanOption]}
                              </button>
                            )}
                          </For>
                          <button
                            type="button"
                            aria-label={`Скрыть ${meta.title}`}
                            onClick={() => toggleWidget(id, false)}
                            class="ml-1 rounded px-1 py-0.5 text-[10px] text-ink-extra-muted hover:bg-hover hover:text-ink"
                          >
                            ×
                          </button>
                        </div>
                      </div>
                    </Show>
                    <div class="min-h-0 flex-1">{renderWidget(id)}</div>
                  </div>
                );
              }}
            </For>
          </div>
        </main>
      </div>

      {/* Desktop right dock panel */}
      <Show when={activeDock() !== 'none'}>
        <aside
          data-testid="home-dock-panel-desktop"
          aria-label={dockTitle()}
          class="hidden w-80 shrink-0 flex-col border-l border-edge-muted/70 bg-surface lg:flex"
        >
          <div class="flex items-center justify-between border-b border-edge-muted/60 px-3 py-2">
            <h2 class="text-[12px] font-semibold text-ink">{dockTitle()}</h2>
            <button
              type="button"
              onClick={() => setActiveDockPanel('none')}
              class="rounded px-1.5 py-0.5 text-[11px] text-ink-muted hover:bg-hover hover:text-ink"
              aria-label="Закрыть панель"
            >
              ×
            </button>
          </div>
          <div class="min-h-0 flex-1 overflow-y-auto p-3">
            {renderDockBody()}
          </div>
        </aside>

        {/* Mobile bottom drawer */}
        <div
          data-testid="home-dock-panel-mobile"
          role="dialog"
          aria-label={dockTitle()}
          class="fixed inset-x-0 bottom-0 z-40 flex max-h-[65vh] flex-col rounded-t-2xl border-t border-edge-muted bg-surface shadow-xl lg:hidden"
        >
          <div class="flex items-center justify-between border-b border-edge-muted/60 px-4 py-2.5">
            <h2 class="text-[12px] font-semibold text-ink">{dockTitle()}</h2>
            <button
              type="button"
              onClick={() => setActiveDockPanel('none')}
              class="rounded px-2 py-0.5 text-[11px] text-ink-muted hover:bg-hover hover:text-ink"
            >
              Закрыть
            </button>
          </div>
          <div class="min-h-0 flex-1 overflow-y-auto p-3">
            {renderDockBody()}
          </div>
        </div>
      </Show>
    </div>
  );
}
