import { t } from '@app/lib/i18n';
import CaretLeftIcon from '@icon/system/regular/caret-left.svg';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import { makeEventListener } from '@solid-primitives/event-listener';
import { createResizeObserver } from '@solid-primitives/resize-observer';
import { Button, cn } from '@ui';
import { createMemo, createSignal, Index, onMount, Show } from 'solid-js';
import {
  type BoardViewport,
  laneInView,
  laneScrollLeft,
} from '../core/board-lanes';

export type ReviewsBoardStageItem = {
  id: string;
  label: string;
  count: string;
};

/**
 * Every stage of the board with its count, above the board while some of its
 * columns are past an edge. The stages in view are marked, and pressing one
 * scrolls to its column, so the keyboard reaches a column with no cards too.
 */
export function ReviewsBoardStages(props: {
  stages: readonly ReviewsBoardStageItem[];
  /** The element that holds the board. */
  board: () => HTMLElement | undefined;
}) {
  const [viewport, setViewport] = createSignal<BoardViewport>(
    { scrollLeft: 0, width: 0, laneWidth: 0 },
    {
      equals: (a, b) =>
        a.scrollLeft === b.scrollLeft &&
        a.width === b.width &&
        a.laneWidth === b.laneWidth,
    }
  );
  const scroller = () =>
    props.board()?.querySelector<HTMLElement>('[data-kanban-board-viewport]') ??
    undefined;
  const measure = () => {
    const element = scroller();
    if (!element) return;
    setViewport({
      scrollLeft: element.scrollLeft,
      width: element.clientWidth,
      laneWidth:
        element.querySelector<HTMLElement>('[data-kanban-board-column]')
          ?.offsetWidth ?? 0,
    });
  };
  onMount(() => {
    const element = scroller();
    if (!element) return;
    makeEventListener(element, 'scroll', measure, { passive: true });
    createResizeObserver(element, measure);
    measure();
  });

  const inView = createMemo(() =>
    props.stages.map((_, index) => laneInView(index, viewport()))
  );
  const first = () => inView().indexOf(true);
  const show = (index: number) => {
    const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
    scroller()?.scrollTo({
      left: laneScrollLeft(index, viewport().laneWidth),
      behavior: reduced ? 'auto' : 'smooth',
    });
  };

  return (
    <Show when={inView().includes(false)}>
      <nav
        aria-label={t('reviewsView.boardStages')}
        class="flex shrink-0 items-center gap-1 px-3 pb-2"
      >
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t('reviewsView.boardPreviousStage')}
          tooltip={t('reviewsView.boardPreviousStage')}
          disabled={inView()[0]}
          onClick={() => show(Math.max(0, first() - 1))}
        >
          <CaretLeftIcon class="size-4" />
        </Button>
        <div class="flex min-w-0 flex-1 flex-wrap gap-1">
          {/* By position, so a new count keeps the focused button. */}
          <Index each={props.stages}>
            {(stage, index) => (
              <button
                type="button"
                data-in-view={inView()[index] ? '' : undefined}
                aria-label={t('reviewsView.boardShowStage', {
                  stage: stage().label,
                  count: stage().count,
                })}
                class={cn(
                  'inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs transition-colors hover:bg-hover hover:text-ink focus-visible:outline-2 focus-visible:outline-accent touch:min-h-11',
                  inView()[index] ? 'bg-active text-ink' : 'text-ink-muted'
                )}
                onClick={() => show(index)}
              >
                <span>{stage().label}</span>
                <span class="text-ink-extra-muted">{stage().count}</span>
              </button>
            )}
          </Index>
        </div>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t('reviewsView.boardNextStage')}
          tooltip={t('reviewsView.boardNextStage')}
          disabled={inView().at(-1)}
          onClick={() =>
            show(Math.min(props.stages.length - 1, Math.max(0, first()) + 1))
          }
        >
          <CaretRightIcon class="size-4" />
        </Button>
      </nav>
    </Show>
  );
}
