import { formatLocale, t } from '@app/lib/i18n';
import { ENABLE_NEW_DOCUMENT_BLOCKS } from '@core/constant/featureFlags';
import Move from '@icon/system/regular/arrows-out-cardinal.svg';
import Crosshair from '@icon/system/regular/crosshair.svg';
import Minus from '@icon/system/regular/minus.svg';
import Plus from '@icon/system/regular/plus.svg';
import { Key } from '@solid-primitives/keyed';
import { createElementSize } from '@solid-primitives/resize-observer';
import { Button } from '@ui';
import {
  createEffect,
  createMemo,
  createSignal,
  createUniqueId,
  on,
  onCleanup,
  Show,
} from 'solid-js';
import {
  type BoardHost,
  createBoardEditor,
} from '../primitives/create-board-editor';
import { BlockCard } from './BlockCard';
import { useBlockReferences } from './BlockReferences';
import { BoardConnectTargets, BoardElements } from './BoardElements';
import { BoardToolbar } from './BoardToolbar';
import { boardConnections, cardsInWindow, connectorPath } from './block-board';
import type { OutlineBlock } from './block-outline';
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
  key: string;
  pointer: number;
  start: CardPosition;
  base: CardPosition;
  point: CardPosition;
};

function BoardCard(props: {
  row: BlockViewRow;
  point: CardPosition;
  zoom: number;
  drag?: Drag;
  onDrag: (next: Drag | undefined) => void;
  onLocate: (row: OutlineBlock) => boolean;
  onMove?: MoveHandler;
  onOpen: (row: BlockViewRow) => void;
  onEdit?: (row: BlockViewRow) => void;
}) {
  const drag = () => props.drag;
  const setDrag = props.onDrag;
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
      data-board-card={props.row.key}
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
        scrollDetails
        onEdit={props.onEdit}
        onOpen={props.onOpen}
        onLocate={props.onLocate}
        handle={
          <Show when={movable()}>
            {(_enabled) => {
              // The browser drops pointer capture without notifying the
              // handle when it is removed after an access change.
              onCleanup(() => setDrag(undefined));
              return (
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
                      key: props.row.key,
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
              );
            }}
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
  /** Sections, arrows, images and nested boards; absent across documents. */
  board?: BoardHost;
}) {
  let viewport!: HTMLDivElement;
  let pan: { pointer: number; x: number; y: number } | undefined;
  const [zoom, setZoom] = createSignal(1);
  const board = createMemo(() => placeBlockCards(props.rows));
  const editor = createBoardEditor({
    host: () => props.board,
    rows: () => props.rows,
    placed: () => board().positions,
    editable: () => !!props.board && !!props.onMove,
    center: () => ({
      x: (viewport.scrollLeft + viewport.clientWidth / 2) / zoom(),
      y: (viewport.scrollTop + viewport.clientHeight / 2) / zoom(),
    }),
  });
  const positions = editor.positions;
  const references = useBlockReferences();
  const help = createUniqueId();
  const size = createElementSize(() => viewport);
  const [focused, setFocused] = createSignal<string>();
  const [drag, setDrag] = createSignal<Drag>();
  // Quantize scrolling so the window only changes once per card-sized step.
  // One extra card on each side keeps partially visible cards mounted.
  const [origin, setOrigin] = createSignal(
    { x: 0, y: 0 },
    {
      equals: (a, b) => a.x === b.x && a.y === b.y,
    }
  );
  function readScroll() {
    setOrigin({
      x: Math.floor(viewport.scrollLeft / zoom() / CARD_WIDTH) * CARD_WIDTH,
      y: Math.floor(viewport.scrollTop / zoom() / CARD_HEIGHT) * CARD_HEIGHT,
    });
  }
  const bounds = createMemo(() => ({
    left: origin().x - CARD_WIDTH,
    top: origin().y - CARD_HEIGHT,
    right: origin().x + (size.width ?? 0) / zoom() + 2 * CARD_WIDTH,
    bottom: origin().y + (size.height ?? 0) / zoom() + 2 * CARD_HEIGHT,
  }));
  const draggedKey = createMemo(() => drag()?.key);
  const mounted = createMemo(() =>
    cardsInWindow(props.visible, positions(), bounds(), focused(), draggedKey())
  );
  const links = createMemo(() =>
    boardConnections(props.visible, references?.edges() ?? [])
  );
  const lines = createMemo(() =>
    connectorPath(links(), positions(), bounds(), drag())
  );

  function locate(row: OutlineBlock) {
    const point = board().positions.get(row.key);
    if (
      !point ||
      !props.visible.some((r) => r.key === row.key && r.id === row.id)
    )
      return false;
    viewport.scrollTo(
      Math.max(
        0,
        (point.x + CARD_WIDTH / 2) * zoom() - viewport.clientWidth / 2
      ),
      Math.max(
        0,
        (point.y + CARD_HEIGHT / 2) * zoom() - viewport.clientHeight / 2
      )
    );
    readScroll();
    queueMicrotask(() => {
      if (!viewport.isConnected) return;
      const card = viewport.querySelector<HTMLElement>(
        `[data-board-card="${CSS.escape(row.key)}"]`
      );
      card
        ?.querySelector<HTMLElement>('[data-view-source]')
        ?.focus({ preventScroll: true });
    });
    return true;
  }

  function navigate(event: KeyboardEvent) {
    if (
      event.altKey ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.isComposing ||
      drag()
    )
      return;
    if (
      event.target !== viewport &&
      !(
        event.target instanceof HTMLElement &&
        event.target.closest('[data-view-source]')
      )
    )
      return;
    const rows = props.visible;
    let row: BlockViewRow | undefined;
    if (event.key === 'Home') row = rows[0];
    else if (event.key === 'End') row = rows.at(-1);
    else if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
      const index = rows.findIndex((item) => item.key === focused());
      const next = index + (event.key === 'ArrowRight' ? 1 : -1);
      row = rows[Math.max(0, Math.min(next, rows.length - 1))];
    }
    if (!row || !locate(row)) return;
    event.preventDefault();
    event.stopPropagation();
  }

  function firstCard() {
    const first = props.visible[0];
    if (!first) return;
    const point = board().positions.get(first.key);
    if (!point) return;
    viewport.scrollTo(
      Math.max(0, point.x - 16) * zoom(),
      Math.max(0, point.y - 16) * zoom()
    );
    readScroll();
  }

  // A matching card may be far outside the current window after filtering.
  // Property edits recreate the rows without changing the first card.
  const firstVisibleKey = createMemo(() => props.visible[0]?.key);
  createEffect(on(firstVisibleKey, firstCard));

  function adjustZoom(delta: number) {
    const previous = zoom();
    const x = viewport.scrollLeft + viewport.clientWidth / 2;
    const y = viewport.scrollTop + viewport.clientHeight / 2;
    const ratio = setZoom(previous + delta) / previous;
    viewport.scrollTo(
      x * ratio - viewport.clientWidth / 2,
      y * ratio - viewport.clientHeight / 2
    );
    readScroll();
  }

  return (
    <div
      class="relative min-h-0 grow"
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || !editor.connecting()) return;
        event.stopPropagation();
        editor.toggleConnecting();
      }}
    >
      <span id={help} class="sr-only">
        {t('markdownEditor.boardKeys')}
      </span>
      <div
        ref={viewport}
        class="absolute inset-0 overflow-auto overscroll-contain"
        data-pager-swipe-ignore=""
        aria-label={t('markdownEditor.viewBoard')}
        aria-describedby={help}
        aria-keyshortcuts="Home End ArrowLeft ArrowRight"
        role="region"
        tabIndex={0}
        onScroll={readScroll}
        onKeyDown={navigate}
        onFocusIn={(event) => {
          if (event.target instanceof HTMLElement) {
            setFocused(
              event.target.closest<HTMLElement>('[data-board-card]')?.dataset
                .boardCard
            );
          }
        }}
        onFocusOut={(event) => {
          if (
            !(
              event.relatedTarget instanceof Node &&
              viewport.contains(event.relatedTarget)
            )
          )
            setFocused(undefined);
        }}
      >
        <div
          class="relative min-h-full min-w-full overflow-hidden"
          style={{
            width: `${(Math.max(board().width, editor.extent().width) + 320) * zoom()}px`,
            height: `${(Math.max(board().height, editor.extent().height) + 320) * zoom()}px`,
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
            <Show when={props.board}>
              {(host) => (
                <BoardElements
                  editor={editor}
                  host={host()}
                  rows={props.visible}
                  drag={drag()}
                  zoom={zoom()}
                  near={(rect) =>
                    rect.x <= bounds().right &&
                    rect.y <= bounds().bottom &&
                    rect.x + rect.width >= bounds().left &&
                    rect.y + rect.height >= bounds().top
                  }
                />
              )}
            </Show>
            <Show when={lines()}>
              <svg
                aria-hidden="true"
                width="1"
                height="1"
                class="pointer-events-none absolute top-0 left-0 overflow-visible text-accent"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linejoin="round"
                stroke-linecap="round"
              >
                <path d={lines()} />
              </svg>
            </Show>
            <Key each={mounted()} by="key">
              {(row) => {
                const key = row().key;
                return (
                  <Show when={positions().get(row().key)}>
                    {(point) => (
                      <BoardCard
                        row={row()}
                        point={point()}
                        zoom={zoom()}
                        drag={drag()?.key === key ? drag() : undefined}
                        onDrag={(next) =>
                          setDrag(
                            (current) =>
                              next ??
                              (current?.key === key ? undefined : current)
                          )
                        }
                        onLocate={locate}
                        onMove={props.onMove}
                        onEdit={props.onEdit}
                        onOpen={props.onOpen}
                      />
                    )}
                  </Show>
                );
              }}
            </Key>
            <BoardConnectTargets editor={editor} rows={mounted()} />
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
      <Show
        when={ENABLE_NEW_DOCUMENT_BLOCKS && editor.editable() && props.board}
      >
        {(host) => <BoardToolbar editor={editor} host={host()} />}
      </Show>
    </div>
  );
}
