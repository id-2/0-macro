import { formatLocale, t } from '@app/lib/i18n';
import CaretLeft from '@icon/system/regular/caret-left.svg';
import CaretRight from '@icon/system/regular/caret-right.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, Scroll } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  type ParentProps,
  Show,
} from 'solid-js';
import { BlockCard, EditBlock, OpenBlock } from './BlockCard';
import { BlockReferenceButton } from './BlockReferences';
import {
  calendarMonth,
  dayValue,
  kanbanField,
  timelineBars,
} from './block-layouts';
import type { BlockViewRow } from './block-views';

export type LayoutProps = {
  onOpen: (row: BlockViewRow) => void;
  onEdit?: (row: BlockViewRow) => void;
  /** Sets a property of a block in this document. */
  onField?: (row: BlockViewRow, name: string, value: string) => void;
};

const COLUMN_PAGE = 90;

function formatDay(day: number, options: Intl.DateTimeFormatOptions) {
  return new Date(day * 86_400_000).toLocaleDateString(formatLocale(), {
    ...options,
    timeZone: 'UTC',
  });
}

/** Moves a block into a drop target by setting one of its properties. */
function createDrag(props: LayoutProps, field: () => string | undefined) {
  const [dragged, setDragged] = createSignal<BlockViewRow>();
  const [over, setOver] = createSignal<string>();
  const movable = (row: BlockViewRow) =>
    !!field() && !!props.onField && !!row.id && !row.source;
  function source(row: BlockViewRow): JSX.HTMLAttributes<HTMLDivElement> {
    return {
      draggable: movable(row),
      onDragStart: (event) => {
        if (!movable(row)) return;
        setDragged(row);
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
        const row = dragged();
        const name = field();
        setDragged(undefined);
        setOver(undefined);
        if (!row || !name) return;
        event.preventDefault();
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
  const [limits, setLimits] = createSignal<Record<string, number>>({});
  const limit = (column: string) => limits()[column] ?? COLUMN_PAGE;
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
      <Scroll orientation="both">
        <div class="flex min-h-full items-start gap-3 p-4">
          <For each={Array.from(props.groups.keys())}>
            {(column) => {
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
                  <Key each={rows().slice(0, limit(column))} by="key">
                    {(row) => (
                      <div {...drag.source(row())}>
                        <BlockCard
                          row={row()}
                          onOpen={props.onOpen}
                          onEdit={props.onEdit}
                        />
                      </div>
                    )}
                  </Key>
                  <Show when={rows().length > limit(column)}>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() =>
                        setLimits((current) => ({
                          ...current,
                          [column]: limit(column) + COLUMN_PAGE,
                        }))
                      }
                    >
                      {t('common.showMore')}
                    </Button>
                  </Show>
                </section>
              );
            }}
          </For>
        </div>
      </Scroll>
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
  const drag = createDrag(props, () => props.field || undefined);
  const shift = (by: number) =>
    setCursor(({ year, month }) => {
      const next = new Date(Date.UTC(year, month + by, 1));
      return { year: next.getUTCFullYear(), month: next.getUTCMonth() };
    });
  const today = dayValue(
    Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86_400_000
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
          {new Date(
            Date.UTC(cursor().year, cursor().month, 1)
          ).toLocaleDateString(formatLocale(), {
            month: 'long',
            year: 'numeric',
            timeZone: 'UTC',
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
      <Scroll orientation="both">
        <div class="grid min-w-[42rem] grid-cols-7 gap-px bg-edge-muted">
          <For each={month().days.slice(0, 7)}>
            {(day) => (
              <div class="bg-inset px-2 py-1 text-xs font-medium text-ink-muted">
                {formatDay(day.day, { weekday: 'short' })}
              </div>
            )}
          </For>
          <For each={month().days}>
            {(day) => (
              <section
                aria-label={formatDay(day.day, { dateStyle: 'full' })}
                class="flex min-h-24 flex-col gap-1 bg-surface p-1"
                classList={{
                  'bg-inset/50 text-ink-muted': !day.inMonth,
                  'outline-2 -outline-offset-2 outline-edge-focus':
                    drag.over() === day.value,
                }}
                {...drag.target(day.value)}
              >
                <span
                  class="self-end px-1 text-xs tabular-nums"
                  classList={{
                    'rounded-full bg-accent text-surface': day.value === today,
                  }}
                >
                  {formatDay(day.day, { day: 'numeric' })}
                </span>
                <Key each={day.rows} by="key">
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
              </section>
            )}
          </For>
        </div>
      </Scroll>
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
  const data = createMemo(() =>
    timelineBars(props.rows, props.field, props.end)
  );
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
      <Scroll orientation="both">
        <ol class="min-w-[36rem] p-2">
          <Key each={data().bars} by={(bar) => bar.row.key}>
            {(bar) => (
              <li class="grid grid-cols-[minmax(10rem,16rem)_1fr] items-center gap-2 border-b border-edge-muted last:border-0">
                <CompactBlock
                  row={bar().row}
                  onOpen={props.onOpen}
                  onEdit={props.onEdit}
                />
                <div class="relative h-6">
                  <div
                    class="absolute inset-y-1 min-w-1.5 rounded-sm bg-accent"
                    style={{
                      left: `${bar().left * 100}%`,
                      width: `${bar().width * 100}%`,
                    }}
                    title={
                      bar().start === bar().end
                        ? formatDay(bar().start, { dateStyle: 'medium' })
                        : `${formatDay(bar().start, { dateStyle: 'medium' })} – ${formatDay(bar().end, { dateStyle: 'medium' })}`
                    }
                  />
                </div>
              </li>
            )}
          </Key>
        </ol>
      </Scroll>
    </DateNotice>
  );
}
