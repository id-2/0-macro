import { formatLocale, t } from '@app/lib/i18n';
import { Button } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { BlockScroll } from './BlockScroll';
import { pivotPage, pivotTable } from './block-pivot';
import type { BlockViewRow } from './block-views';

function format(value: number | undefined) {
  return value === undefined
    ? '—'
    : value.toLocaleString(formatLocale(), { maximumSignificantDigits: 15 });
}

// Every cell of a page is mounted, including empty ones, so both axes are
// paged: two properties with many values would otherwise mount their product.
const ROWS_PER_PAGE = 90;
const COLUMNS_PER_PAGE = 24;

function Pager(props: {
  page: ReturnType<typeof pivotPage>;
  label: string;
  previous: string;
  next: string;
  onPage: (page: number) => void;
}) {
  let previousButton!: HTMLButtonElement;
  let nextButton!: HTMLButtonElement;

  function go(page: number, pressed: HTMLButtonElement) {
    const focused = pressed.ownerDocument.activeElement === pressed;
    props.onPage(page);

    // A disabled button loses keyboard focus; hand it to the other one.
    if (focused && pressed.disabled)
      (pressed === nextButton ? previousButton : nextButton).focus();
  }

  return (
    <Show when={props.page.last > 0}>
      <div class="flex items-center gap-2">
        <Button
          ref={previousButton}
          size="sm"
          variant="ghost"
          disabled={props.page.page === 0}
          onClick={() => go(props.page.page - 1, previousButton)}
        >
          {props.previous}
        </Button>
        <span role="status" class="tabular-nums">
          {props.label}
        </span>
        <Button
          ref={nextButton}
          size="sm"
          variant="ghost"
          disabled={props.page.page === props.page.last}
          onClick={() => go(props.page.page + 1, nextButton)}
        >
          {props.next}
        </Button>
      </div>
    </Show>
  );
}

/** Counts or sums of blocks by two properties at once. */
export function BlockPivot(props: {
  rows: readonly BlockViewRow[];
  rowBy: string;
  columnBy: string;
  measure?: string;
}) {
  const table = createMemo(() =>
    pivotTable(props.rows, props.rowBy, props.columnBy, props.measure)
  );
  const [rowPage, setRowPage] = createSignal(0);
  const [columnPage, setColumnPage] = createSignal(0);
  const rows = createMemo(() =>
    pivotPage(table().rows, rowPage(), ROWS_PER_PAGE)
  );
  const columns = createMemo(() =>
    pivotPage(table().columns, columnPage(), COLUMNS_PER_PAGE)
  );
  const label = (value: string) => value || t('markdownEditor.viewNoValue');
  return (
    <>
      <Show when={rows().last > 0 || columns().last > 0}>
        <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-edge-muted px-3 py-2 text-xs">
          <Pager
            page={rows()}
            label={t('markdownEditor.viewPivotRowPage', {
              start: rows().start + 1,
              end: rows().start + rows().values.length,
              total: table().rows.length,
            })}
            previous={t('markdownEditor.viewPivotPreviousRows')}
            next={t('markdownEditor.viewPivotNextRows')}
            onPage={setRowPage}
          />
          <Pager
            page={columns()}
            label={t('markdownEditor.viewPivotColumnPage', {
              start: columns().start + 1,
              end: columns().start + columns().values.length,
              total: table().columns.length,
            })}
            previous={t('markdownEditor.viewPivotPreviousColumns')}
            next={t('markdownEditor.viewPivotNextColumns')}
            onPage={setColumnPage}
          />
        </div>
      </Show>
      <BlockScroll orientation="both" scrollbars="both">
        <table class="border-collapse text-sm tabular-nums">
          <caption class="sr-only">
            {props.measure
              ? t('markdownEditor.viewPivotSum', { name: props.measure })
              : t('markdownEditor.viewPivotCount')}
          </caption>
          <thead class="sticky top-0 z-1 bg-surface text-xs text-ink-muted">
            <tr class="border-b border-edge-muted">
              <td class="min-w-32 px-3 py-2" />
              <For each={columns().values}>
                {(column) => (
                  <th
                    scope="col"
                    class="max-w-52 min-w-20 px-3 py-2 text-end font-medium wrap-anywhere"
                  >
                    {label(column)}
                  </th>
                )}
              </For>
              <th scope="col" class="px-3 py-2 text-end font-medium">
                {t('markdownEditor.viewPivotTotal')}
              </th>
            </tr>
          </thead>
          <tbody>
            <For each={rows().values}>
              {(row) => (
                <tr class="border-b border-edge-muted">
                  <th
                    scope="row"
                    class="max-w-64 px-3 py-1.5 text-start font-medium wrap-anywhere"
                  >
                    {label(row)}
                  </th>
                  <For each={columns().values}>
                    {(column) => (
                      <td class="px-3 py-1.5 text-end">
                        {format(table().cell(row, column))}
                      </td>
                    )}
                  </For>
                  <td class="px-3 py-1.5 text-end font-medium">
                    {format(table().rowTotals.get(row))}
                  </td>
                </tr>
              )}
            </For>
          </tbody>
          <tfoot>
            <tr>
              <th scope="row" class="px-3 py-1.5 text-start font-medium">
                {t('markdownEditor.viewPivotTotal')}
              </th>
              <For each={columns().values}>
                {(column) => (
                  <td class="px-3 py-1.5 text-end font-medium">
                    {format(table().columnTotals.get(column))}
                  </td>
                )}
              </For>
              <td class="px-3 py-1.5 text-end font-semibold">
                {format(table().total)}
              </td>
            </tr>
          </tfoot>
        </table>
      </BlockScroll>
    </>
  );
}
