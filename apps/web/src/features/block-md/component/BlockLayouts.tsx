import { formatLocale, t } from '@app/lib/i18n';
import Down from '@icon/system/regular/arrow-down.svg';
import Up from '@icon/system/regular/arrow-up.svg';
import CaretLeft from '@icon/system/regular/caret-left.svg';
import CaretRight from '@icon/system/regular/caret-right.svg';
import Indent from '@icon/system/regular/text-indent.svg';
import Outdent from '@icon/system/regular/text-outdent.svg';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  mergeProps,
  type ParentProps,
  Show,
} from 'solid-js';
import { createStore } from 'solid-js/store';
import { BlockCard, EditBlock, OpenBlock } from './BlockCard';
import { BlockReferenceButton } from './BlockReferences';
import { BlockScroll } from './BlockScroll';
import {
  calendarMonth,
  dayNumber,
  dayValue,
  kanbanField,
  type OutlineNode,
  outlineLanes,
  outlineTree,
  timelineBars,
  utcDay,
} from './block-layouts';
import type { BlockViewRow } from './block-views';
import { GrowingRows } from './GrowingRows';
import type { OutlineMove } from './outline-edit';

/** Restructures the document's outline from a view. */
export type OutlineEdit = {
  options: (
    row: BlockViewRow
  ) => Partial<Record<OutlineMove, boolean>> | undefined;
  move: (row: BlockViewRow, direction: OutlineMove) => void;
};

export type LayoutProps = {
  onOpen: (row: BlockViewRow) => void;
  onEdit?: (row: BlockViewRow) => void;
  /** Sets a property of a block in this document. */
  onField?: (row: BlockViewRow, name: string, value: string) => void;
  outline?: OutlineEdit;
};

/** Columns likely to be on screen at once. Later ones fill as they come near. */
const FIRST_COLUMNS = 6;
/** How many blocks a calendar day shows before it is opened up. */
const DAY_PAGE = 5;

function formatDay(day: number, options: Intl.DateTimeFormatOptions) {
  return new Date(day * 86_400_000).toLocaleDateString(formatLocale(), {
    ...options,
    timeZone: 'UTC',
  });
}

/** Moves a block into a drop target by setting one of its properties. */
function createDrag(props: LayoutProps, field: () => string | undefined) {
  // The property is fixed when the drag starts, so a view that changes its
  // grouping mid-drag cannot write the value into another property.
  const [dragged, setDragged] = createSignal<{
    row: BlockViewRow;
    name: string;
  }>();
  const [over, setOver] = createSignal<string>();
  const movable = (row: BlockViewRow) =>
    !!field() && !!props.onField && !!row.id && !row.source;
  function source(row: BlockViewRow): JSX.HTMLAttributes<HTMLDivElement> {
    return {
      draggable: movable(row),
      onDragStart: (event) => {
        const name = field();
        if (!movable(row) || !name) return;
        setDragged({ row, name });
        event.dataTransfer?.setData('text/plain', row.text);
        if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
      },
      onDragEnd: () => {
        setDragged(undefined);
        setOver(undefined);
      },
    };
  }
  function target(value: string): JSX.HTMLAttributes<HTMLElement> {
    return {
      onDragOver: (event) => {
        if (!dragged()) return;
        event.preventDefault();
        setOver(value);
      },
      onDragLeave: (event) => {
        const next = event.relatedTarget;
        if (!(next instanceof Node && event.currentTarget.contains(next)))
          setOver((current) => (current === value ? undefined : current));
      },
      onDrop: (event) => {
        const drag = dragged();
        setDragged(undefined);
        setOver(undefined);
        if (!drag || drag.name !== field()) return;
        event.preventDefault();
        const { row, name } = drag;
        if ((row.fields[name] ?? '') !== value)
          props.onField?.(row, name, value);
      },
    };
  }
  return { source, target, over };
}

function Count(props: { value: number }) {
  return (
    <span class="text-xs font-normal text-ink-muted tabular-nums">
      {props.value.toLocaleString(formatLocale())}
    </span>
  );
}

/** Columns of cards, one per value of the grouping property. Dragging a
 * card to another column sets that property. */
export function BlockKanban(
  props: LayoutProps & {
    group: string;
    groups: ReadonlyMap<string, BlockViewRow[]>;
  }
) {
  const drag = createDrag(props, () => kanbanField(props.group));
  const [scroller, setScroller] = createSignal<HTMLDivElement>();
  // On a board that edits, a column stays a drop target after its last card
  // leaves it, and a property's columns always include one that clears it.
  // A read-only board shows only the values it currently reads.
  const columns = createMemo(
    (previous: { group: string; columns: string[] }) => {
      const editing = !!props.onField && !!kanbanField(props.group);
      const kept =
        editing && previous.group === props.group ? previous.columns : [];
      const next = new Set(kept);
      for (const column of props.groups.keys()) next.add(column);
      if (editing) next.add('');
      return { group: props.group, columns: [...next] };
    },
    { group: props.group, columns: [] }
  );
  return (
    <Show
      when={props.group}
      fallback={
        <p
          role="status"
          class="flex grow items-center justify-center p-4 text-sm text-ink-muted"
        >
          {t('markdownEditor.viewChooseColumns')}
        </p>
      }
    >
      <BlockScroll orientation="both" scrollRef={setScroller}>
        <div class="flex min-h-full items-start gap-3 p-4">
          <For each={columns().columns}>
            {(column, position) => {
              const rows = () => props.groups.get(column) ?? [];
              return (
                <section
                  aria-label={column || t('markdownEditor.viewNoValue')}
                  class="flex w-64 shrink-0 flex-col gap-2 rounded-lg bg-inset p-2"
                  classList={{
                    'outline-2 outline-edge-focus': drag.over() === column,
                  }}
                  {...drag.target(column)}
                >
                  <h3 class="flex items-center gap-2 px-1 text-sm font-medium wrap-anywhere">
                    {column || t('markdownEditor.viewNoValue')}
                    <Count value={rows().length} />
                  </h3>
                  <GrowingRows
                    rows={rows()}
                    first={position() < FIRST_COLUMNS ? 6 : 0}
                    scroller={scroller()}
                  >
                    {(row) => (
                      <div {...drag.source(row())}>
                        <BlockCard
                          row={row()}
                          onOpen={props.onOpen}
                          onEdit={props.onEdit}
                        />
                      </div>
                    )}
                  </GrowingRows>
                </section>
              );
            }}
          </For>
        </div>
      </BlockScroll>
    </Show>
  );
}

function CompactBlock(props: LayoutProps & { row: BlockViewRow }) {
  return (
    <div class="flex items-center rounded-md bg-surface">
      <div class="min-w-0 grow">
        <OpenBlock row={props.row} onOpen={props.onOpen} />
      </div>
      <BlockReferenceButton row={props.row} />
      <EditBlock row={props.row} onEdit={props.onEdit} />
    </div>
  );
}

function DateNotice(props: ParentProps<{ field: string }>) {
  return (
    <Show
      when={props.field}
      fallback={
        <p
          role="status"
          class="flex grow items-center justify-center p-4 text-sm text-ink-muted"
        >
          {t('markdownEditor.viewNoDateFields')}
        </p>
      }
    >
      {props.children}
    </Show>
  );
}

/** A month of days. Dragging a block to another day sets its date. */
export function BlockCalendar(
  props: LayoutProps & { rows: readonly BlockViewRow[]; field: string }
) {
  const now = new Date();
  const [cursor, setCursor] = createSignal({
    year: now.getFullYear(),
    month: now.getMonth(),
  });
  const month = createMemo(() =>
    calendarMonth(props.rows, props.field, cursor().year, cursor().month)
  );
  const [opened, setOpened] = createStore<Record<number, boolean>>({});
  // A block dropped on a day with more blocks than it shows stays in sight.
  const drag = createDrag(
    mergeProps(props, {
      get onField() {
        const set = props.onField;
        return (
          set &&
          ((row: BlockViewRow, name: string, value: string) => {
            const day = dayNumber(value);
            if (day !== undefined) setOpened(day, true);
            set(row, name, value);
          })
        );
      },
    }),
    () => props.field || undefined
  );
  const shift = (by: number) =>
    setCursor(({ year, month }) => {
      const next = new Date(utcDay(year, month + by, 1) * 86_400_000);
      return { year: next.getUTCFullYear(), month: next.getUTCMonth() };
    });
  const today = dayValue(
    utcDay(now.getFullYear(), now.getMonth(), now.getDate())
  );
  return (
    <DateNotice field={props.field}>
      <div class="flex shrink-0 flex-wrap items-center gap-2 border-b border-edge-muted px-3 py-2">
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t('markdownEditor.viewPreviousMonth')}
          tooltip={t('markdownEditor.viewPreviousMonth')}
          onClick={() => shift(-1)}
        >
          <CaretLeft class="size-4 touch:size-5" />
        </Button>
        <h3 class="min-w-36 text-center text-sm font-medium" aria-live="polite">
          {formatDay(utcDay(cursor().year, cursor().month, 1), {
            month: 'long',
            year: 'numeric',
          })}
        </h3>
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={t('markdownEditor.viewNextMonth')}
          tooltip={t('markdownEditor.viewNextMonth')}
          onClick={() => shift(1)}
        >
          <CaretRight class="size-4 touch:size-5" />
        </Button>
        <Button
          size="sm"
          variant="ghost"
          onClick={() =>
            setCursor({ year: now.getFullYear(), month: now.getMonth() })
          }
        >
          {t('markdownEditor.viewToday')}
        </Button>
        <Show when={month().undated}>
          <span class="ml-auto text-xs text-ink-muted">
            {t('markdownEditor.viewUndated', { count: month().undated })}
          </span>
        </Show>
      </div>
      <BlockScroll orientation="both">
        <div class="grid min-w-[42rem] grid-cols-7 gap-px bg-edge-muted">
          <For each={month().days.slice(0, 7)}>
            {(day) => (
              <div class="bg-inset px-2 py-1 text-xs font-medium text-ink-muted">
                {formatDay(day.day, { weekday: 'short' })}
              </div>
            )}
          </For>
          <Key each={month().days} by="day">
            {(day) => {
              let section!: HTMLElement;
              const rows = () =>
                opened[day().day] ? day().rows : day().rows.slice(0, DAY_PAGE);
              return (
                <section
                  ref={section}
                  aria-label={formatDay(day().day, { dateStyle: 'full' })}
                  class="flex min-h-24 flex-col gap-1 bg-surface p-1"
                  classList={{
                    'bg-inset/50 text-ink-muted': !day().inMonth,
                    'outline-2 -outline-offset-2 outline-edge-focus':
                      drag.over() === day().value,
                  }}
                  {...(dayNumber(day().value) === undefined
                    ? {}
                    : drag.target(day().value))}
                >
                  <span
                    class="self-end px-1 text-xs tabular-nums"
                    classList={{
                      'rounded-full bg-accent text-surface':
                        day().value === today,
                    }}
                  >
                    {formatDay(day().day, { day: 'numeric' })}
                  </span>
                  <Key each={rows()} by="key">
                    {(row) => (
                      <div {...drag.source(row())}>
                        <CompactBlock
                          row={row()}
                          onOpen={props.onOpen}
                          onEdit={props.onEdit}
                        />
                      </div>
                    )}
                  </Key>
                  <Show when={day().rows.length > rows().length}>
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={t('markdownEditor.viewDayMore', {
                        count: day().rows.length - DAY_PAGE,
                      })}
                      onClick={(event) => {
                        // This button goes, so its focus moves on to what it showed.
                        const focused =
                          document.activeElement === event.currentTarget;
                        setOpened(day().day, true);
                        if (focused)
                          section
                            .querySelectorAll<HTMLElement>('[data-view-source]')
                            [DAY_PAGE]?.focus();
                      }}
                    >
                      +{day().rows.length - DAY_PAGE}
                    </Button>
                  </Show>
                </section>
              );
            }}
          </Key>
        </div>
      </BlockScroll>
    </DateNotice>
  );
}

/** Bars from each block's start date to its end date on one time axis. */
export function BlockTimeline(
  props: LayoutProps & {
    rows: readonly BlockViewRow[];
    field: string;
    end?: string;
  }
) {
  const [scroller, setScroller] = createSignal<HTMLDivElement>();
  const data = createMemo(() =>
    timelineBars(props.rows, props.field, props.end)
  );
  const bars = createMemo(
    () => new Map(data().bars.map((bar) => [bar.row.key, bar]))
  );
  const rows = createMemo(() => data().bars.map((bar) => bar.row));
  return (
    <DateNotice field={props.field}>
      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-edge-muted px-3 py-2 text-xs text-ink-muted">
        <Show when={data().days}>
          <span>
            {formatDay(data().from, { dateStyle: 'medium' })} –{' '}
            {formatDay(data().to, { dateStyle: 'medium' })}
          </span>
        </Show>
        <Show when={data().undated}>
          <span>
            {t('markdownEditor.viewUndated', { count: data().undated })}
          </span>
        </Show>
      </div>
      <BlockScroll orientation="both" scrollRef={setScroller}>
        <ol class="min-w-[36rem] p-2">
          <GrowingRows rows={rows()} first={16} scroller={scroller()} end="li">
            {(row, index) => (
              <Show when={bars().get(row().key)}>
                {(bar) => (
                  <li
                    aria-setsize={rows().length}
                    aria-posinset={index() + 1}
                    class="grid grid-cols-[minmax(10rem,16rem)_1fr] items-center gap-2 border-b border-edge-muted last:border-0"
                  >
                    <div class="min-w-0">
                      <CompactBlock
                        row={row()}
                        onOpen={props.onOpen}
                        onEdit={props.onEdit}
                      />
                      <span class="px-2 text-xs text-ink-muted tabular-nums">
                        {bar().start === bar().end
                          ? formatDay(bar().start, { dateStyle: 'medium' })
                          : `${formatDay(bar().start, { dateStyle: 'medium' })} – ${formatDay(bar().end, { dateStyle: 'medium' })}`}
                      </span>
                    </div>
                    <div class="relative h-6">
                      {/* A one-day bar keeps a visible width without leaving the axis. */}
                      <div
                        class="absolute inset-y-1 min-w-1.5 rounded-sm bg-accent"
                        style={{
                          left: `min(${bar().left * 100}%, 100% - 0.375rem)`,
                          width: `${bar().width * 100}%`,
                        }}
                      />
                    </div>
                  </li>
                )}
              </Show>
            )}
          </GrowingRows>
        </ol>
      </BlockScroll>
    </DateNotice>
  );
}

function shallowest(rows: readonly BlockViewRow[]) {
  let top = Infinity;
  for (const row of rows) top = Math.min(top, row.depth);
  return top;
}

/** The blocks in document order, indented by nesting. */
export function BlockOutlineList(
  props: LayoutProps & { rows: readonly BlockViewRow[] }
) {
  const [scroller, setScroller] = createSignal<HTMLDivElement>();
  const top = createMemo(() => shallowest(props.rows));
  return (
    <BlockScroll orientation="both" scrollRef={setScroller}>
      <ol class="flex flex-col gap-0.5 p-3">
        <GrowingRows
          rows={props.rows}
          first={36}
          scroller={scroller()}
          end="li"
        >
          {(row, index) => (
            <li
              aria-setsize={props.rows.length}
              aria-posinset={index() + 1}
              style={{ 'padding-inline-start': `${row().depth - top()}rem` }}
            >
              <CompactBlock
                row={row()}
                onOpen={props.onOpen}
                onEdit={props.onEdit}
              />
            </li>
          )}
        </GrowingRows>
      </ol>
    </BlockScroll>
  );
}

/** The keys of the visible rows when a filter hides any of all rows. */
function shown(props: {
  all: readonly BlockViewRow[];
  rows: readonly BlockViewRow[];
}) {
  return props.rows.length === props.all.length
    ? undefined
    : new Set(props.rows.map((row) => row.key));
}

/** Each top-level section in its own column. */
export function BlockLanes(
  props: LayoutProps & {
    all: readonly BlockViewRow[];
    rows: readonly BlockViewRow[];
  }
) {
  const [scroller, setScroller] = createSignal<HTMLDivElement>();
  const data = createMemo(() => outlineLanes(props.all, shown(props)));
  return (
    <BlockScroll orientation="both" scrollRef={setScroller}>
      <div class="flex min-h-full items-start gap-3 p-4">
        <Key each={data().lanes} by={(lane) => lane.head.key}>
          {(lane, position) => (
            <section
              aria-label={lane().head.text || t('markdownEditor.emptyBlock')}
              class="flex w-72 shrink-0 flex-col gap-1 rounded-lg bg-inset p-2"
            >
              <div class="flex items-center gap-2 font-medium">
                <div class="min-w-0 grow">
                  <CompactBlock
                    row={lane().head}
                    onOpen={props.onOpen}
                    onEdit={props.onEdit}
                  />
                </div>
                <Count value={lane().rows.length} />
              </div>
              <GrowingRows
                rows={lane().rows}
                first={position() < FIRST_COLUMNS ? 22 : 0}
                scroller={scroller()}
              >
                {(row) => (
                  <div
                    style={{
                      'padding-inline-start': `${row().depth - data().top - 1}rem`,
                    }}
                  >
                    <CompactBlock
                      row={row()}
                      onOpen={props.onOpen}
                      onEdit={props.onEdit}
                    />
                  </div>
                )}
              </GrowingRows>
            </section>
          )}
        </Key>
      </div>
    </BlockScroll>
  );
}

const MIND_KEYS: Record<string, OutlineMove> = {
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowRight: 'indent',
  ArrowLeft: 'outdent',
};

/**
 * The outline as a tree of branches. Moving the selected branch up, down,
 * in or out moves it, with its children, in the document's outline.
 */
export function BlockMindMap(
  props: LayoutProps & {
    all: readonly BlockViewRow[];
    rows: readonly BlockViewRow[];
  }
) {
  let map!: HTMLDivElement;
  const tree = createMemo(() => outlineTree(props.all, shown(props)));
  const [selected, setSelected] = createSignal<string>();
  const current = createMemo(() =>
    props.rows.find((row) => row.key === selected())
  );
  const options = createMemo(() => {
    const row = current();
    return row && props.outline?.options(row);
  });
  function move(direction: OutlineMove) {
    const row = current();
    if (!row || !options()?.[direction]) return;
    props.outline?.move(row, direction);
    // Keep focus on the branch where it lands.
    queueMicrotask(() => {
      for (const node of map.querySelectorAll<HTMLElement>('[data-mind-node]'))
        if (node.dataset.mindNode === row.key) node.focus();
    });
  }
  const action = (direction: OutlineMove, label: string, icon: JSX.Element) => (
    <Button
      size="icon-sm"
      variant="ghost"
      disabled={!options()?.[direction]}
      aria-label={label}
      tooltip={`${label} (Alt+${{ up: '↑', down: '↓', indent: '→', outdent: '←' }[direction]})`}
      onClick={() => move(direction)}
    >
      {icon}
    </Button>
  );
  function Branch(branch: { node: OutlineNode }) {
    const row = () => branch.node.row;
    return (
      <li class="flex items-center gap-6">
        <button
          type="button"
          data-mind-node={row().key}
          aria-pressed={selected() === row().key}
          class="max-w-56 shrink-0 rounded-lg border border-edge-muted bg-surface px-3 py-1.5 text-start text-sm wrap-anywhere not-touch:hover:border-edge-focus focus-visible:outline-2 focus-visible:outline-edge-focus"
          classList={{
            'border-edge-focus bg-inset': selected() === row().key,
            'font-semibold': row().heading,
          }}
          onClick={() => setSelected(row().key)}
          onDblClick={() => props.onOpen(row())}
          onKeyDown={(event) => {
            const direction = MIND_KEYS[event.key];
            if (!event.altKey || !direction) return;
            setSelected(row().key);
            if (!options()?.[direction]) return;
            event.preventDefault();
            move(direction);
          }}
        >
          <span dir="auto" class="line-clamp-3">
            {row().text || t('markdownEditor.emptyBlock')}
          </span>
        </button>
        <Show when={branch.node.children.length}>
          <ul class="flex flex-col gap-2 border-s border-edge-muted ps-6">
            <Key each={branch.node.children} by={(child) => child.row.key}>
              {(child) => <Branch node={child()} />}
            </Key>
          </ul>
        </Show>
      </li>
    );
  }
  return (
    <>
      <div class="flex min-h-10 shrink-0 flex-wrap items-center gap-1 border-b border-edge-muted px-3 py-1">
        <Show
          when={current()}
          fallback={
            <span class="text-xs text-ink-muted">
              {t('markdownEditor.viewMindMapHint')}
            </span>
          }
        >
          {(row) => (
            <>
              <div class="min-w-0 max-w-80 grow">
                <OpenBlock row={row()} onOpen={props.onOpen} />
              </div>
              <EditBlock row={row()} onEdit={props.onEdit} />
              <Show when={props.outline && options()}>
                {action('up', t('markdownEditor.outlineUp'), <Up />)}
                {action('down', t('markdownEditor.outlineDown'), <Down />)}
                {action(
                  'outdent',
                  t('markdownEditor.outlineOutdent'),
                  <Outdent />
                )}
                {action(
                  'indent',
                  t('markdownEditor.outlineIndent'),
                  <Indent />
                )}
              </Show>
            </>
          )}
        </Show>
      </div>
      <BlockScroll orientation="both">
        <div ref={map} class="p-6">
          <ul class="flex flex-col gap-2">
            <Key each={tree()} by={(node) => node.row.key}>
              {(node) => <Branch node={node()} />}
            </Key>
          </ul>
        </div>
      </BlockScroll>
    </>
  );
}
