import { t } from '@app/lib/i18n';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import ArrowRightIcon from '@icon/system/regular/arrow-right.svg';
import DragIcon from '@icon/system/regular/dots-six-vertical.svg';
import EyeSlashIcon from '@icon/system/regular/eye-slash.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import PulseIcon from '@icon/system/regular/pulse.svg';
import SlidersIcon from '@icon/system/regular/sliders-horizontal.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Button, Checkbox, cn } from '@ui';
import { createMemo, createSignal, For, type JSX, Show } from 'solid-js';
import {
  HOME_WIDGET_CATALOG,
  HOME_WIDGET_META_MAP,
  HOME_WIDGET_SPANS,
} from './home-widget-catalog';
import type { HomeWidgetId, HomeWidgetSpan } from './types';
import { useHomeLayout } from './use-home-layout';

const SPAN_CLASS: Record<HomeWidgetSpan, string> = {
  '1/3': '@3xl/home:col-span-2',
  '1/2': '@3xl/home:col-span-3',
  '2/3': '@3xl/home:col-span-4',
  full: '@3xl/home:col-span-6',
};

const SPAN_LABEL = {
  '1/3': 'home.widthThird',
  '1/2': 'home.widthHalf',
  '2/3': 'home.widthTwoThirds',
  full: 'home.widthFull',
} as const;

const widgetTitle = (id: HomeWidgetId) => t(HOME_WIDGET_META_MAP[id].title);

export type HomeBentoViewProps = {
  renderWidget: (id: HomeWidgetId) => JSX.Element;
  renderActivityDock: () => JSX.Element;
};

type HomeLayout = ReturnType<typeof useHomeLayout>;

/** What can be done in edit mode, and the ways out of it. */
function EditBanner(props: {
  layout: HomeLayout;
  onFinish: () => void;
  announcement: string;
}) {
  let heading!: HTMLHeadingElement;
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
            onClick={() => {
              props.layout.save();
              props.onFinish();
            }}
          >
            {t('home.done')}
          </Button>
        </div>
      </div>
      <span class="sr-only" aria-live="polite">
        {props.announcement}
      </span>
      <fieldset data-testid="widget-catalog" class="min-w-0">
        <legend class="mb-1.5 text-xs text-ink-muted">
          {t('home.catalogHelp')}
        </legend>
        <div class="flex flex-wrap gap-x-4 gap-y-2">
          <For each={HOME_WIDGET_CATALOG}>
            {(meta) => (
              <Checkbox
                checked={props.layout
                  .visibleWidgets()
                  .some((widget) => widget.id === meta.id)}
                onChange={(checked: boolean) =>
                  props.layout.toggleWidget(meta.id, checked)
                }
                class="flex min-h-6 items-center gap-2 text-sm text-ink touch:min-h-9"
              >
                <Checkbox.Input />
                <Checkbox.Control>
                  <Checkbox.Indicator />
                </Checkbox.Control>
                <Checkbox.Label>{t(meta.title)}</Checkbox.Label>
              </Checkbox>
            )}
          </For>
        </div>
      </fieldset>
    </section>
  );
}

/** The bar above a widget in edit mode: place, width and visibility. */
function WidgetControls(props: {
  id: HomeWidgetId;
  span: HomeWidgetSpan;
  first: boolean;
  last: boolean;
  onMove: (step: -1 | 1) => void;
  onSpan: (span: HomeWidgetSpan) => void;
  onHide: () => void;
}) {
  const title = () => widgetTitle(props.id);
  let earlier!: HTMLButtonElement;
  let later!: HTMLButtonElement;
  /** Moving a widget moves its buttons, and an element that moves loses focus. */
  const move = (step: -1 | 1) => {
    props.onMove(step);
    queueMicrotask(() => {
      const pressed = step === -1 ? earlier : later;
      const other = step === -1 ? later : earlier;
      (pressed.disabled ? other : pressed).focus();
    });
  };

  return (
    <div class="mb-1.5 flex flex-wrap items-center gap-1.5 rounded-xl border border-dashed border-edge bg-panel px-2 py-1.5">
      <DragIcon
        class="size-4 shrink-0 cursor-grab text-ink-muted touch:hidden"
        aria-hidden="true"
      />
      <span class="min-w-0 flex-1 basis-24 text-xs font-medium text-ink wrap-break-word">
        {title()}
      </span>
      <Button
        ref={earlier}
        variant="ghost"
        size="icon-xs"
        disabled={props.first}
        aria-label={t('home.moveEarlier', { title: title() })}
        tooltip={t('home.moveEarlier', { title: title() })}
        onClick={() => move(-1)}
      >
        <ArrowLeftIcon class="size-4" />
      </Button>
      <Button
        ref={later}
        variant="ghost"
        size="icon-xs"
        disabled={props.last}
        aria-label={t('home.moveLater', { title: title() })}
        tooltip={t('home.moveLater', { title: title() })}
        onClick={() => move(1)}
      >
        <ArrowRightIcon class="size-4" />
      </Button>
      <Button
        variant="ghost"
        size="xs"
        aria-label={t('home.hideWidgetNamed', { title: title() })}
        onClick={() => props.onHide()}
      >
        <EyeSlashIcon class="size-4" />
        {t('home.hideWidget')}
      </Button>
      {/* One column has a single width, so the choice shows where it applies. */}
      <div
        role="group"
        aria-label={t('home.widthLabel', { title: title() })}
        class="hidden basis-full flex-wrap gap-1 @3xl/home:flex"
      >
        <For each={HOME_WIDGET_SPANS}>
          {(span) => (
            <Button
              variant="ghost"
              size="xs"
              aria-pressed={props.span === span}
              onClick={() => props.onSpan(span)}
            >
              {t(SPAN_LABEL[span])}
            </Button>
          )}
        </For>
      </div>
    </div>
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
      class="flex size-full min-h-0 min-w-0 bg-panel text-ink"
    >
      <div class="@container/home flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <header class="flex shrink-0 flex-wrap items-center justify-between gap-2 px-4 pt-3 pb-1 touch:pt-(--mobile-content-inset-top)">
          <h1 class="text-base font-medium text-ink">{t('home.title')}</h1>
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
            <Show when={!layout.editing()}>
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

        <Show when={layout.editing()}>
          <EditBanner
            layout={layout}
            announcement={announcement()}
            onFinish={focusCustomize}
          />
        </Show>

        <main
          class="min-h-0 flex-1 overflow-y-auto px-4 py-3"
          onDragOver={(event) => {
            if (draggedId()) event.preventDefault();
          }}
          onDrop={(event) => {
            event.preventDefault();
            drop();
          }}
        >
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
          <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
            {props.renderActivityDock()}
          </div>
        </aside>
      </Show>
    </div>
  );
}
