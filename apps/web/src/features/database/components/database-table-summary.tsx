import { formatLocale, t } from '@app/lib/i18n';
import PlusIcon from '@icon/system/regular/plus.svg';
import { Key } from '@solid-primitives/keyed';
import { Dropdown } from '@ui/components/Dropdown';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  type ColumnCalculation,
  summarizeColumn,
  summarizeMoney,
} from '../core/column-summary';
import type { DatabaseViewColumn } from '../core/database-view';
import { type DatabaseRow, formatCellValue } from '../core/table';

const calculations: {
  value: ColumnCalculation;
  label: string;
  numeric?: boolean;
}[] = [
  {
    value: 'none',
    get label() {
      return t('databaseView.none');
    },
  },
  {
    value: 'count',
    get label() {
      return t('databaseView.countFilled');
    },
  },
  {
    value: 'unique',
    get label() {
      return t('databaseView.countUnique');
    },
  },
  {
    value: 'sum',
    get label() {
      return t('databaseView.sum');
    },
    numeric: true,
  },
  {
    value: 'average',
    get label() {
      return t('databaseView.average');
    },
    numeric: true,
  },
  {
    value: 'min',
    get label() {
      return t('databaseView.min');
    },
    numeric: true,
  },
  {
    value: 'max',
    get label() {
      return t('databaseView.max');
    },
    numeric: true,
  },
];
const format = {
  format: (value: number) =>
    new Intl.NumberFormat(formatLocale(), { maximumFractionDigits: 6 }).format(
      value
    ),
};

/** Shares the grid's column tracks and scroll container so totals stay aligned. */
export function DatabaseTableSummary(props: {
  columns: DatabaseViewColumn[];
  rows: DatabaseRow[];
  hasMoreRows?: boolean;
  template: string;
  addColumn: boolean;
}) {
  return (
    <div
      role="row"
      data-grid-summary
      aria-label={
        props.hasMoreRows
          ? t('databaseView.loadedSummary')
          : t('databaseView.tableSummary')
      }
      class="sticky bottom-0 z-2 grid h-10 shrink-0 border-t border-edge-muted bg-panel text-xs"
      style={{ 'grid-template-columns': props.template }}
    >
      <div
        role="gridcell"
        aria-colspan={props.columns.length ? 2 : 1}
        class="sticky left-0 z-1 flex min-w-0 items-center gap-1 border-r border-edge-muted/40 bg-panel px-4 text-ink-muted"
        style={{ 'grid-column': props.columns.length ? 'span 2' : 'span 1' }}
      >
        <span class="tabular-nums text-ink">
          {format.format(props.rows.length)}
        </span>
        <span>
          {props.hasMoreRows
            ? t('databaseView.recordsLoaded', { count: props.rows.length })
            : t('databaseView.recordsInView', { count: props.rows.length })}
        </span>
      </div>
      <Key each={props.columns.slice(1)} by="id">
        {(column) => <SummaryCell column={column()} rows={props.rows} />}
      </Key>
      <Show when={props.addColumn}>
        <div role="gridcell" />
      </Show>
    </div>
  );
}

function SummaryCell(props: {
  column: DatabaseViewColumn;
  rows: DatabaseRow[];
}) {
  const numeric = () =>
    props.column.dataType === 'NUMBER' &&
    !props.column.isMultiSelect &&
    !props.column.relation;
  const [choice, setChoice] = createSignal<ColumnCalculation>();
  const options = () =>
    calculations.filter((option) => !option.numeric || numeric());
  const calculation = () =>
    options().find(
      (option) => option.value === (choice() ?? (numeric() ? 'sum' : 'none'))
    ) ?? calculations[0];
  const value = createMemo(() =>
    summarizeColumn(
      props.rows.map((row) => row.cells[props.column.id] ?? null),
      calculation().value
    )
  );
  const displayed = () => {
    if (props.column.percentage && calculation().numeric) {
      const current = value();
      return current === null ? '—' : formatCellValue(props.column, current);
    }
    if (props.column.currencyColumnId && calculation().numeric) {
      return (
        summarizeMoney(props.column, props.rows, calculation().value)
          .map(({ currency, value }) => `${currency} ${format.format(value)}`)
          .join(' · ') || '—'
      );
    }
    const current = value();
    return current === null ? '—' : format.format(current);
  };
  return (
    <div
      role="gridcell"
      class="flex min-w-0 items-center justify-start border-r border-edge-muted/40 px-2"
    >
      <Dropdown>
        <Dropdown.Trigger
          size="sm"
          variant="ghost"
          class="h-7 min-w-0 gap-1.5 rounded-none border-0 px-2 text-xs font-normal text-ink-muted"
          aria-label={t('databaseView.calculationFor', {
            column: props.column.name,
            name: calculation().label,
          })}
        >
          <Show
            when={calculation().value !== 'none'}
            fallback={
              <>
                <PlusIcon class="size-3.5 shrink-0" />
                <span>{t('databaseView.addCalculation')}</span>
              </>
            }
          >
            <span class="truncate tabular-nums text-ink" title={displayed()}>
              {displayed()}
            </span>
            <span class="truncate lowercase">{calculation().label}</span>
          </Show>
        </Dropdown.Trigger>
        <Dropdown.Content>
          <Dropdown.Group>
            <Dropdown.GroupLabel>{props.column.name}</Dropdown.GroupLabel>
            <For each={options()}>
              {(option) => (
                <Dropdown.Item onSelect={() => setChoice(option.value)}>
                  {option.label}
                </Dropdown.Item>
              )}
            </For>
          </Dropdown.Group>
        </Dropdown.Content>
      </Dropdown>
    </div>
  );
}
