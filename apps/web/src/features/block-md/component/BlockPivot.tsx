import { formatLocale, t } from '@app/lib/i18n';
import { Scroll } from '@ui';
import { createMemo, For } from 'solid-js';
import { pivotTable } from './block-pivot';
import type { BlockViewRow } from './block-views';

function format(value: number | undefined) {
  return value === undefined
    ? '—'
    : value.toLocaleString(formatLocale(), { maximumSignificantDigits: 15 });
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
  const label = (value: string) => value || t('markdownEditor.viewNoValue');
  return (
    <Scroll orientation="both">
      <table class="border-collapse text-sm tabular-nums">
        <caption class="sr-only">
          {props.measure
            ? t('markdownEditor.viewPivotSum', { name: props.measure })
            : t('markdownEditor.viewPivotCount')}
        </caption>
        <thead class="sticky top-0 z-1 bg-surface text-xs text-ink-muted">
          <tr class="border-b border-edge-muted">
            <td class="min-w-32 px-3 py-2" />
            <For each={table().columns}>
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
          <For each={table().rows}>
            {(row) => (
              <tr class="border-b border-edge-muted">
                <th
                  scope="row"
                  class="max-w-64 px-3 py-1.5 text-start font-medium wrap-anywhere"
                >
                  {label(row)}
                </th>
                <For each={table().columns}>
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
            <For each={table().columns}>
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
    </Scroll>
  );
}
