import { formatLocale, t } from '@app/lib/i18n';
import Move from '@icon/system/regular/arrows-out-cardinal.svg';
import Crosshair from '@icon/system/regular/crosshair.svg';
import Minus from '@icon/system/regular/minus.svg';
import Plus from '@icon/system/regular/plus.svg';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { createEffect, createMemo, createSignal, on, Show } from 'solid-js';
import { BlockCard } from './BlockCard';
import {
  type BlockViewRow,
  CARD_HEIGHT,
  CARD_WIDTH,
  type CardPosition,
  offsetCard,
  placeBlockCards,
} from './block-views';

type MoveHandler = (row: BlockViewRow, position: CardPosition) => void;

type Drag = {
  pointer: number;
  start: CardPosition;
  base: CardPosition;
  point: CardPosition;
};

function BoardCard(props: {
  row: BlockViewRow;
  point: CardPosition;
  zoom: number;
  onMove?: MoveHandler;
  onOpen: (row: BlockViewRow) => void;
  onEdit?: (row: BlockViewRow) => void;
}) {
  const [drag, setDrag] = createSignal<Drag>();
  const movable = () => props.row.id && props.onMove && props.onEdit;
  const position = () => drag()?.point ?? props.point;

  function move(event: PointerEvent, commit: boolean) {
    const current = drag();
    if (!current || current.pointer !== event.pointerId) return;
    if (
      !movable() ||
      current.base.x !== props.point.x ||
      current.base.y !== props.point.y
    ) {
      setDrag(undefined);
      return;
    }
    const point = offsetCard(
      current.base,
      (event.clientX - current.start.x) / props.zoom,
      (event.clientY - current.start.y) / props.zoom
    );
    if (!commit) {
      setDrag({ ...current, point });
      return;
    }
    setDrag(undefined);
    if (point.x !== current.base.x || point.y !== current.base.y)
      props.onMove?.(props.row, point);
  }

  function keyboardMove(event: KeyboardEvent) {
    if (event.key === 'Escape' && drag()) {
      event.stopPropagation();
      setDrag(undefined);
      return;
    }
    if (!movable() || drag() || event.ctrlKey || event.metaKey || event.altKey)
      return;
    const step = event.shiftKey ? 64 : 8;
    const dx =
      Number(event.key === 'ArrowRight') - Number(event.key === 'ArrowLeft');
    const dy =
      Number(event.key === 'ArrowDown') - Number(event.key === 'ArrowUp');
    if (!dx && !dy) return;
    event.preventDefault();
    event.stopPropagation();
    props.onMove?.(props.row, offsetCard(props.point, dx * step, dy * step));
    if (event.currentTarget instanceof HTMLElement) {
      event.currentTarget.scrollIntoView({
        block: 'nearest',
        inline: 'nearest',
      });
    }
  }

  return (
    <div
      class="absolute focus-within:z-10 [content-visibility:auto]"
      classList={{ 'z-20 shadow-md': !!drag() }}
      style={{
        left: `${position().x}px`,
        top: `${position().y}px`,
        width: `${CARD_WIDTH}px`,
        height: `${CARD_HEIGHT}px`,
      }}
    >
      <BlockCard
        row={props.row}
        onEdit={props.onEdit}
        onOpen={props.onOpen}
        handle={
          <Show when={movable()}>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={t('markdownEditor.viewMove')}
              tooltip={t('markdownEditor.viewMove')}
              class="touch-none cursor-grab active:cursor-grabbing"
              onPointerDown={(event) => {
                if (event.button !== 0 || !event.isPrimary) return;
                event.stopPropagation();
                event.currentTarget.setPointerCapture(event.pointerId);
                setDrag({
                  pointer: event.pointerId,
                  start: { x: event.clientX, y: event.clientY },
                  base: props.point,
                  point: props.point,
                });
              }}
              onPointerMove={(event) => move(event, false)}
              onPointerUp={(event) => move(event, true)}
              onPointerCancel={() => setDrag(undefined)}
              onLostPointerCapture={() => setDrag(undefined)}
              onKeyDown={keyboardMove}
            >
              <Move class="size-4 touch:size-5" />
            </Button>
          </Show>
        }
      />
    </div>
  );
}

export function BlockWhiteboard(props: {
  rows: readonly BlockViewRow[];
  visible: readonly BlockViewRow[];
  onMove?: MoveHandler;
  onOpen: (row: BlockViewRow) => void;
  onEdit?: (row: BlockViewRow) => void;
}) {
  let viewport!: HTMLDivElement;
  let pan: { pointer: number; x: number; y: number } | undefined;
  const [zoom, setZoom] = createSignal(1);
  const board = createMemo(() => placeBlockCards(props.rows));

  function firstCard() {
    const first = props.visible[0];
    if (!first) return;
    const point = board().positions.get(first.key);
    if (!point) return;
    viewport.scrollTo(
      Math.max(0, point.x - 16) * zoom(),
      Math.max(0, point.y - 16) * zoom()
    );
  }

  // A matching card may be far outside the current window after filtering.
  createEffect(on(() => props.visible[0]?.key, firstCard));

  function adjustZoom(delta: number) {
    const previous = zoom();
    const x = viewport.scrollLeft + viewport.clientWidth / 2;
    const y = viewport.scrollTop + viewport.clientHeight / 2;
    const ratio = setZoom(previous + delta) / previous;
    viewport.scrollTo(
      x * ratio - viewport.clientWidth / 2,
      y * ratio - viewport.clientHeight / 2
    );
  }

  return (
    <div class="relative min-h-0 grow">
      <div
        ref={viewport}
        class="absolute inset-0 overflow-auto overscroll-contain"
        data-pager-swipe-ignore=""
        aria-label={t('markdownEditor.viewBoard')}
        role="region"
        tabIndex={0}
      >
        <div
          class="relative min-h-full min-w-full overflow-hidden"
          style={{
            width: `${(board().width + 320) * zoom()}px`,
            height: `${(board().height + 320) * zoom()}px`,
            'background-image':
              'radial-gradient(var(--color-edge) 1px, transparent 1px)',
            'background-size': `${20 * zoom()}px ${20 * zoom()}px`,
          }}
          onPointerDown={(event) => {
            if (
              event.target !== event.currentTarget ||
              event.pointerType !== 'mouse' ||
              event.button !== 0
            )
              return;
            event.currentTarget.setPointerCapture(event.pointerId);
            pan = {
              pointer: event.pointerId,
              x: viewport.scrollLeft + event.clientX,
              y: viewport.scrollTop + event.clientY,
            };
          }}
          onPointerMove={(event) => {
            if (pan?.pointer === event.pointerId)
              viewport.scrollTo(pan.x - event.clientX, pan.y - event.clientY);
          }}
          onLostPointerCapture={() => {
            pan = undefined;
          }}
        >
          <div
            class="absolute top-0 left-0 origin-top-left"
            style={{ transform: `scale(${zoom()})` }}
          >
            <Key each={props.visible} by="key">
              {(row) => (
                <Show when={board().positions.get(row().key)}>
                  {(point) => (
                    <BoardCard
                      row={row()}
                      point={point()}
                      zoom={zoom()}
                      onMove={props.onMove}
                      onEdit={props.onEdit}
                      onOpen={props.onOpen}
                    />
                  )}
                </Show>
              )}
            </Key>
          </div>
        </div>
      </div>
      <div class="absolute bottom-3 left-3 flex items-center gap-1 rounded-full border border-edge-muted bg-surface p-1 shadow-sm">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t('markdownEditor.viewZoomOut')}
          tooltip={t('markdownEditor.viewZoomOut')}
          disabled={zoom() <= 0.5}
          onClick={() => adjustZoom(-0.25)}
        >
          <Minus class="size-4 touch:size-5" />
        </Button>
        <span class="text-xs tabular-nums">
          {zoom().toLocaleString(formatLocale(), { style: 'percent' })}
        </span>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t('markdownEditor.viewZoomIn')}
          tooltip={t('markdownEditor.viewZoomIn')}
          disabled={zoom() >= 2}
          onClick={() => adjustZoom(0.25)}
        >
          <Plus class="size-4 touch:size-5" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t('markdownEditor.viewHome')}
          tooltip={t('markdownEditor.viewHome')}
          onClick={firstCard}
        >
          <Crosshair class="size-4 touch:size-5" />
        </Button>
      </div>
    </div>
  );
}
