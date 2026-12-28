import { type TranslationKey, t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import PlusIcon from '@icon/system/regular/plus.svg';
import PulseIcon from '@icon/system/regular/pulse.svg';
import SlidersIcon from '@icon/system/regular/sliders-horizontal.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Button, cn } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  on,
  Show,
} from 'solid-js';
import {
  WidgetCatalog,
  WidgetControls,
  widgetTitle,
} from './HomeWidgetControls';
import { HOME_WIDGET_META_MAP } from './home-widget-catalog';
import type { HomeWidgetId, HomeWidgetSpan } from './types';
import { type HomeLayoutSource, useHomeLayout } from './use-home-layout';

const SPAN_CLASS: Record<HomeWidgetSpan, string> = {
  '1/3': '@3xl/home:col-span-2',
  '1/2': '@3xl/home:col-span-3',
  '2/3': '@3xl/home:col-span-4',
  full: '@3xl/home:col-span-6',
};

export type HomeBentoViewProps = {
  renderWidget: (id: HomeWidgetId) => JSX.Element;
  renderActivityDock: () => JSX.Element;
  /** Told which widgets are on screen, first to last, once arranging is over. */
  onShown?: (ids: readonly HomeWidgetId[]) => void;
  /** Beside the title: the switch between Home's pages. */
  pages?: JSX.Element;
  /** Another page of Home, shown instead of the widgets. */
  page?: () => JSX.Element;
};

type HomeLayout = ReturnType<typeof useHomeLayout>;

const SOURCE_LABEL = {
  personal: 'home.sourcePersonal',
  team: 'home.sourceTeam',
  global: 'home.sourceGlobal',
  builtin: 'home.sourceBuiltin',
} as const satisfies Record<HomeLayoutSource, TranslationKey>;

/** What the team's members start with, for those who may set it. */
function TeamDefault(props: { team: HomeLayout['team'] }) {
  const change = (write: () => Promise<unknown>, done: TranslationKey) =>
    fireAndForget(
      write().then(
        () => toast.success(t(done)),
        () => toast.failure(t('home.saveFailed'))
      ),
      'home-layout'
    );
  return (
    <section
      aria-label={t('home.teamDefaultTitle')}
      class="flex flex-wrap items-center gap-x-4 gap-y-2"
    >
      <p class="min-w-0 flex-1 basis-64 text-xs text-ink-muted">
        {t('home.teamDefaultHelp')}
      </p>
      <Show when={props.team.hasDefault()}>
        <Button
          variant="ghost"
          size="sm"
          disabled={props.team.saving()}
          onClick={() => change(props.team.clear, 'home.teamDefaultCleared')}
        >
          {t('home.teamDefaultClear')}
        </Button>
      </Show>
      <Button
        variant="secondary"
        size="sm"
        disabled={props.team.saving()}
        onClick={() => change(props.team.save, 'home.teamDefaultSaved')}
      >
        {t('home.teamDefaultSave')}
      </Button>
    </section>
  );
}

/** What can be done in edit mode, and the ways out of it. */
function EditBanner(props: {
  layout: HomeLayout;
  onFinish: () => void;
  announcement: string;
}) {
  let heading!: HTMLHeadingElement;
  const save = () =>
    fireAndForget(
      props.layout
        .save()
        .then(props.onFinish, () => toast.failure(t('home.saveFailed'))),
      'home-layout'
    );
  return (
    <section
      ref={(element) =>
        queueMicrotask(() => element.isConnected && heading.focus())
      }
      aria-label={t('home.editTitle')}
      data-testid="home-edit-banner"
      class="flex max-h-[45%] shrink-0 flex-col gap-3 overflow-y-auto border-b border-edge-muted bg-selected px-4 py-3"
    >
      <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div class="min-w-0 flex-1 basis-64">
          <h2
            ref={heading}
            tabIndex={-1}
            class="text-sm font-medium text-ink outline-none"
          >
            {t('home.editTitle')}
          </h2>
          <p class="text-xs text-ink-muted">{t('home.editHelp')}</p>
          <Show when={props.layout.source()}>
            {(source) => (
              <p class="text-xs text-ink-muted">{t(SOURCE_LABEL[source()])}</p>
            )}
          </Show>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => props.layout.resetDraft()}
          >
            {t('home.reset')}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              props.layout.cancel();
              props.onFinish();
            }}
          >
            {t('home.cancel')}
          </Button>
          <Button
            variant="primary"
            size="sm"
            disabled={props.layout.saving()}
            onClick={save}
          >
            {t('home.done')}
          </Button>
        </div>
      </div>
      <span class="sr-only" aria-live="polite">
        {props.announcement}
      </span>
      <WidgetCatalog
        shown={props.layout.visibleWidgets().map((widget) => widget.id)}
        onToggle={props.layout.toggleWidget}
      />
      <Show when={props.layout.team.canEdit()}>
        <TeamDefault team={props.layout.team} />
      </Show>
    </section>
  );
}

/** Home's widget grid, its edit mode and the activity panel beside it. */
export function HomeBentoView(props: HomeBentoViewProps) {
  const layout = useHomeLayout();
  const [draggedId, setDraggedId] = createSignal<HomeWidgetId>();
  const [targetId, setTargetId] = createSignal<HomeWidgetId>();
  const [announcement, setAnnouncement] = createSignal('');
  let customizeButton: HTMLButtonElement | undefined;

  const visibleIds = createMemo(() => layout.visibleWidgets().map((w) => w.id));
  createEffect(
    on(
      [visibleIds, layout.editing, () => props.page],
      ([ids, editing, page]) => {
        if (!editing && !page) props.onShown?.(ids);
      }
    )
  );
  const activityOpen = () => layout.layout().activeDockPanel === 'activity';

  const announcePlace = (id: HomeWidgetId) =>
    setAnnouncement(
      t('home.moved', {
        title: widgetTitle(id),
        position: visibleIds().indexOf(id) + 1,
        total: visibleIds().length,
      })
    );

  const endDrag = () => {
    setDraggedId(undefined);
    setTargetId(undefined);
  };
  // A drop between two widgets counts for the one the pointer passed last.
  const drop = () => {
    const source = draggedId();
    const target = targetId();
    if (source && target && source !== target) {
      layout.reorderWidgets(source, target);
      announcePlace(source);
    }
    endDrag();
  };

  const focusCustomize = () => queueMicrotask(() => customizeButton?.focus());

  return (
    <div
      data-testid="home-bento-view"
      class="flex size-full min-h-0 min-w-0 bg-panel theme-backdrop text-ink"
    >
      <div class="@container/home flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <header class="flex shrink-0 flex-wrap items-center justify-between gap-2 px-4 pt-3 pb-1 touch:pt-(--mobile-content-inset-top)">
          <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h1 class="text-base font-medium text-ink">{t('home.title')}</h1>
            {props.pages}
          </div>
          <div class="flex flex-wrap items-center gap-1">
            <Show when={layout.layout().showActivityToggle}>
              <Button
                variant="ghost"
                size="sm"
                aria-pressed={activityOpen()}
                onClick={() => layout.toggleDockPanel('activity')}
              >
                <PulseIcon class="size-4" />
                {t('home.activity')}
              </Button>
            </Show>
            <Show when={!layout.editing() && !props.page}>
              <Button
                ref={(element: HTMLButtonElement) => {
                  customizeButton = element;
                }}
                variant="ghost"
                size="sm"
                onClick={() => layout.startEditing()}
              >
                <SlidersIcon class="size-4" />
                {t('home.customize')}
              </Button>
            </Show>
          </div>
        </header>

        <Show when={layout.editing() && !props.page}>
          <EditBanner
            layout={layout}
            announcement={announcement()}
            onFinish={focusCustomize}
          />
        </Show>

        <main
          class="min-h-0 flex-1 overflow-y-auto px-4 py-3 touch:pb-[calc(max(var(--safe-bottom,0px),var(--mobile-content-inset-bottom,0px))+16px)]"
          onDragOver={(event) => {
            if (draggedId()) event.preventDefault();
          }}
          onDrop={(event) => {
            event.preventDefault();
            drop();
          }}
        >
          <Show when={!props.page} fallback={props.page?.()}>
            <div class="mx-auto grid max-w-[1440px] grid-cols-1 items-stretch gap-3 @3xl/home:grid-cols-6">
              <For
                each={visibleIds()}
                fallback={
                  <div class="col-span-full flex flex-col items-center gap-3 py-16 text-center">
                    <p class="text-sm text-ink-muted">{t('home.noWidgets')}</p>
                    <Show when={!layout.editing()}>
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => layout.startEditing()}
                      >
                        <PlusIcon class="size-4" />
                        {t('home.addWidget')}
                      </Button>
                    </Show>
                  </div>
                }
              >
                {(id, index) => {
                  const span = createMemo(
                    () =>
                      layout.layout().widgets.find((w) => w.id === id)?.span ??
                      HOME_WIDGET_META_MAP[id].defaultSpan
                  );
                  return (
                    <div
                      data-testid={`bento-slot-${id}`}
                      data-span={span()}
                      draggable={layout.editing()}
                      onDragStart={(event) => {
                        setDraggedId(id);
                        if (!event.dataTransfer) return;
                        event.dataTransfer.effectAllowed = 'move';
                        event.dataTransfer.setData('text/plain', id);
                      }}
                      onDragOver={() => {
                        if (draggedId()) setTargetId(id);
                      }}
                      onDragEnd={endDrag}
                      class={cn(
                        'flex min-w-0 flex-col',
                        SPAN_CLASS[span()],
                        draggedId() === id && 'opacity-50',
                        targetId() === id &&
                          draggedId() !== id &&
                          'rounded-2xl outline-2 outline-offset-2 outline-accent'
                      )}
                    >
                      <Show when={layout.editing()}>
                        <WidgetControls
                          draggable
                          id={id}
                          span={span()}
                          first={index() === 0}
                          last={index() === visibleIds().length - 1}
                          onMove={(step) => {
                            layout.moveWidget(id, step);
                            announcePlace(id);
                          }}
                          onSpan={(next) => layout.setWidgetSpan(id, next)}
                          onHide={() => layout.toggleWidget(id, false)}
                        />
                      </Show>
                      <div class="min-h-0 flex-1" inert={layout.editing()}>
                        {props.renderWidget(id)}
                      </div>
                    </div>
                  );
                }}
              </For>
            </div>
          </Show>
        </main>
      </div>

      <Show when={activityOpen()}>
        <aside
          data-testid="home-dock-panel"
          aria-label={t('home.activity')}
          class="flex w-80 shrink-0 flex-col border-l border-edge-muted bg-surface max-lg:fixed max-lg:inset-x-0 max-lg:bottom-0 max-lg:z-40 max-lg:max-h-[65vh] max-lg:w-full max-lg:rounded-t-2xl max-lg:border-t max-lg:border-l-0 max-lg:shadow-xl"
        >
          <div class="flex items-center justify-between px-4 pt-3 pb-1">
            <h2 class="text-sm font-medium text-ink">{t('home.activity')}</h2>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={t('home.closePanel')}
              onClick={() => layout.toggleDockPanel('activity')}
            >
              <XIcon class="size-4" />
            </Button>
          </div>
          <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-3 touch:pb-[calc(max(var(--safe-bottom,0px),var(--mobile-content-inset-bottom,0px))+16px)]">
            {props.renderActivityDock()}
          </div>
        </aside>
      </Show>
    </div>
  );
}
