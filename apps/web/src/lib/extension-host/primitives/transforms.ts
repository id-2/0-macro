/**
 * The interpreter of `contentTransform` operations. Host code only: a package
 * declares `hideWhere`, `badgeWhere`, `relabel`, `sortBy` and `groupBy` over
 * the fields of a list, and nothing it ships runs here. Items are never
 * changed; a transform only picks, orders and decorates their ids, so a
 * write from a view still reads the source data.
 *
 * Every result is checked: the visible ids are a subset of the input ids
 * without repeats. A result that breaks the contract is dropped, the list
 * keeps its previous shape and the contribution is charged one error.
 */
import type { TransformOp, TransformTarget } from '@rox-one/extension-sdk';
import type { ContributionOf, PackageId } from '../core/types';

/** Reads one declared field of an item. */
export type FieldReader<T> = (item: T, field: string) => unknown;

export type TransformDecoration = {
  badges: string[];
  label?: string;
  group?: string;
};

/** What one contribution's operations produce over the visible ids. */
export type TransformOutput = {
  /** Visible ids, in display order. */
  ids: string[];
  /** Ids `hideWhere` removed. */
  hidden: string[];
  decorations: Record<string, TransformDecoration>;
};

export type TransformRow = {
  key: string;
  packageId: PackageId;
  contribution: ContributionOf<'contentTransform'>;
};

export type TransformView<T> = {
  items: T[];
  /** How many items each package hid. Empty when nothing is hidden. */
  hidden: { packageId: PackageId; count: number }[];
  decoration(id: string): TransformDecoration | undefined;
};

function matches(value: unknown, values: readonly string[]): boolean {
  if (value === undefined || value === null) return false;
  return values.includes(String(value));
}

function compare(a: unknown, b: unknown): number {
  const missingA = a === undefined || a === null;
  const missingB = b === undefined || b === null;
  if (missingA || missingB) return Number(missingA) - Number(missingB);
  if (typeof a === 'number' && typeof b === 'number') return a - b;
  return String(a).localeCompare(String(b), undefined, { numeric: true });
}

/** Runs the operations of one contribution. Pure; the input is not touched. */
export function runOps<T>(
  ops: readonly TransformOp[],
  ids: readonly string[],
  byId: ReadonlyMap<string, T>,
  read: FieldReader<T>,
  translate: (labelKey: string) => string,
  options: { showHidden: boolean }
): TransformOutput {
  let visible = [...ids];
  const hidden: string[] = [];
  const decorations: Record<string, TransformDecoration> = {};
  const decorate = (id: string) => {
    decorations[id] ??= { badges: [] };
    return decorations[id];
  };
  const field = (id: string, name: string) => {
    const item = byId.get(id);
    return item === undefined ? undefined : read(item, name);
  };
  for (const op of ops) {
    switch (op.op) {
      case 'hideWhere': {
        if (options.showHidden) break;
        const kept: string[] = [];
        for (const id of visible) {
          if (matches(field(id, op.when.field), op.when.values))
            hidden.push(id);
          else kept.push(id);
        }
        visible = kept;
        break;
      }
      case 'badgeWhere':
        for (const id of visible) {
          if (matches(field(id, op.when.field), op.when.values)) {
            decorate(id).badges.push(translate(op.labelKey));
          }
        }
        break;
      case 'relabel':
        for (const id of visible) {
          if (matches(field(id, op.when.field), op.when.values)) {
            decorate(id).label = translate(op.labelKey);
          }
        }
        break;
      case 'sortBy': {
        const sign = op.descending ? -1 : 1;
        visible = visible
          .map((id, index) => ({ id, index, value: field(id, op.field) }))
          .sort((a, b) => sign * compare(a.value, b.value) || a.index - b.index)
          .map((entry) => entry.id);
        break;
      }
      case 'groupBy':
        for (const id of visible) {
          const value = field(id, op.field);
          decorate(id).group =
            value === undefined || value === null ? '' : String(value);
        }
        break;
    }
  }
  return { ids: visible, hidden, decorations };
}

/** True when the output keeps to the contract: a subset of the input, no repeats. */
export function keepsContract(
  input: readonly string[],
  output: TransformOutput
): boolean {
  const known = new Set(input);
  const seen = new Set<string>();
  for (const id of [...output.ids, ...output.hidden]) {
    if (!known.has(id) || seen.has(id)) return false;
    seen.add(id);
  }
  return Object.keys(output.decorations).every((id) => known.has(id));
}

/**
 * Applies every transform of a list in key order. A contribution whose
 * output breaks the contract is skipped and reported through `onViolation`.
 * `run` defaults to the interpreter; tests pass another to prove the check.
 */
export function applyTransforms<T>(input: {
  rows: readonly TransformRow[];
  items: readonly T[];
  idOf: (item: T) => string;
  read: FieldReader<T>;
  translate: (row: TransformRow, labelKey: string) => string;
  showHidden: boolean;
  onViolation: (key: string) => void;
  run?: typeof runOps<T>;
}): TransformView<T> {
  const byId = new Map(input.items.map((item) => [input.idOf(item), item]));
  const run = input.run ?? runOps<T>;
  let ids = input.items.map(input.idOf);
  const hidden: { packageId: PackageId; count: number }[] = [];
  const decorations: Record<string, TransformDecoration> = {};
  const rows = [...input.rows].sort((a, b) =>
    a.key < b.key ? -1 : a.key > b.key ? 1 : 0
  );
  for (const row of rows) {
    const output = run(
      row.contribution.ops,
      ids,
      byId,
      input.read,
      (labelKey) => input.translate(row, labelKey),
      { showHidden: input.showHidden }
    );
    if (!keepsContract(ids, output)) {
      input.onViolation(row.key);
      continue;
    }
    ids = output.ids;
    if (output.hidden.length > 0) {
      hidden.push({ packageId: row.packageId, count: output.hidden.length });
    }
    for (const [id, decoration] of Object.entries(output.decorations)) {
      decorations[id] ??= { badges: [] };
      const current = decorations[id];
      current.badges.push(...decoration.badges);
      if (decoration.label !== undefined) current.label = decoration.label;
      if (decoration.group !== undefined) current.group = decoration.group;
    }
  }
  return {
    items: ids.flatMap((id) => {
      const item = byId.get(id);
      return item === undefined ? [] : [item];
    }),
    hidden,
    decoration: (id) => decorations[id],
  };
}

/** The `contentTransform` rows of one list. */
export function transformRowsFor(
  rows: readonly TransformRow[],
  target: TransformTarget
): TransformRow[] {
  return rows.filter((row) => row.contribution.target === target);
}
