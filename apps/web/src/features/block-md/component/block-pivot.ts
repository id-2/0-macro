import { blockField } from './block-rules';
import type { BlockViewRow } from './block-views';

/**
 * A pivot table: one row per value of `rowBy`, one column per value of
 * `columnBy`, each cell counting its blocks or, with `measure`, summing that
 * number property. Values keep their order of first appearance; a block
 * without a usable number adds nothing to a sum.
 */
export function pivotTable(
  rows: readonly BlockViewRow[],
  rowBy: string,
  columnBy: string,
  measure?: string
) {
  const rowValues = new Map<string, number>();
  const columnValues = new Map<string, number>();
  const cells = new Map<string, number>();
  let total = 0;
  for (const row of rows) {
    let value = 1;
    if (measure) {
      const raw = row.fields[measure];
      value = row.fieldTypes?.[measure] === 'number' && raw ? Number(raw) : NaN;
      if (!Number.isFinite(value)) value = 0;
    }
    const r = rowBy ? blockField(row, rowBy) : '';
    const c = columnBy ? blockField(row, columnBy) : '';
    rowValues.set(r, (rowValues.get(r) ?? 0) + value);
    columnValues.set(c, (columnValues.get(c) ?? 0) + value);
    const cell = `${r}\u0000${c}`;
    cells.set(cell, (cells.get(cell) ?? 0) + value);
    total += value;
  }
  return {
    rows: [...rowValues.keys()],
    columns: [...columnValues.keys()],
    rowTotals: rowValues,
    columnTotals: columnValues,
    cell: (row: string, column: string) => cells.get(`${row}\u0000${column}`),
    total,
  };
}
