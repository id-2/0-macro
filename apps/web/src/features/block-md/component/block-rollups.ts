import { z } from 'zod';
import type { BlockViewRow } from './block-views';

/** How a rollup combines a number property of the blocks that relate to it. */
export const ROLLUP_OPS = ['sum', 'count', 'average', 'min', 'max'] as const;
export type RollupOp = (typeof ROLLUP_OPS)[number];

const draft = z.strictObject({
  /** The object id of the block that holds the rollup: blocks relate to it. */
  of: z.string().max(64),
  /** The relation property those blocks name it in. */
  relation: z.string().trim().max(80),
  /** The number property to combine; a count needs none. */
  property: z.string().trim().max(80),
  op: z.enum(ROLLUP_OPS),
});
export type Rollup = z.infer<typeof draft>;

/** The settings a rollup field stores, complete or not. */
export function readRollup(value: string): Rollup | undefined {
  try {
    return draft.safeParse(JSON.parse(value)).data;
  } catch {
    return;
  }
}

/** The settings of a rollup that can be calculated. */
export function parseRollup(value: string | undefined): Rollup | undefined {
  const rollup = value ? readRollup(value) : undefined;
  if (!rollup?.of || !rollup.relation) return;
  return rollup.op === 'count' || rollup.property ? rollup : undefined;
}

/** The object ids of the blocks a relation names. */
export function relatedIds(value: string | undefined) {
  return [...new Set(value?.split(/\s+/).filter(Boolean))];
}

export function validRelation(value: string) {
  return relatedIds(value).every((id) => /^[\w-]{1,64}$/.test(id));
}

function fieldNames(row: BlockViewRow, type: 'relation' | 'rollup') {
  return Object.keys(row.fields).filter(
    (name) => row.fieldTypes?.[name] === type
  );
}

/** The properties whose shown value is worked out rather than stored. */
export function derivedNames(rows: readonly BlockViewRow[]) {
  return new Set(
    rows.flatMap((row) => [
      ...fieldNames(row, 'relation'),
      ...fieldNames(row, 'rollup'),
    ])
  );
}

export function relationTargets(rows: readonly BlockViewRow[]) {
  return rows.flatMap((row) =>
    fieldNames(row, 'relation').flatMap((name) => relatedIds(row.fields[name]))
  );
}

/** Which blocks the rollups of `rows` need: per relation property, the
 * object ids they must name. */
export function rollupSources(rows: readonly BlockViewRow[]) {
  const sources = new Map<string, Set<string>>();
  for (const row of rows)
    for (const name of fieldNames(row, 'rollup')) {
      const rollup = parseRollup(row.fields[name]);
      if (!rollup) continue;
      const ids = sources.get(rollup.relation) ?? new Set();
      sources.set(rollup.relation, ids.add(rollup.of));
    }
  return [...sources]
    .map(([relation, ids]) => ({ relation, ids: [...ids].sort() }))
    .sort((a, b) => (a.relation < b.relation ? -1 : 1));
}

/** Finds the blocks that name an object in a relation property. */
export function indexRelated(rows: readonly BlockViewRow[]) {
  const index = new Map<string, Map<string, BlockViewRow[]>>();
  for (const row of rows)
    for (const name of fieldNames(row, 'relation')) {
      const targets = index.get(name) ?? new Map<string, BlockViewRow[]>();
      index.set(name, targets);
      for (const id of relatedIds(row.fields[name]))
        targets.set(id, [...(targets.get(id) ?? []), row]);
    }
  return (relation: string, id: string): readonly BlockViewRow[] =>
    index.get(relation)?.get(id) ?? [];
}

/** The combined value, or undefined when there is no number to combine. */
export function rollupValue(
  { op, property }: Rollup,
  rows: readonly BlockViewRow[]
) {
  if (op === 'count') return rows.length;
  const values = rows.flatMap((row) => {
    const value = row.fields[property];
    const number = Number(value);
    return row.fieldTypes?.[property] === 'number' &&
      value &&
      Number.isFinite(number)
      ? [number]
      : [];
  });
  const sum = values.reduce((total, value) => total + value, 0);
  if (op === 'sum') return sum;
  if (!values.length) return;
  if (op === 'average') return sum / values.length;
  return values.reduce((a, b) =>
    op === 'min' ? Math.min(a, b) : Math.max(a, b)
  );
}

/**
 * Rows with each relation shown as the names of its blocks and each rollup as
 * its number, so that views search, sort, filter and group by what is shown.
 * A rollup stays empty until `related` is known: part of a total is not one.
 */
export function deriveRows(
  rows: readonly BlockViewRow[],
  sources: {
    name: (id: string) => string;
    related: ReturnType<typeof indexRelated> | undefined;
  }
): BlockViewRow[] {
  return rows.map((row) => {
    const relations = fieldNames(row, 'relation');
    const rollups = fieldNames(row, 'rollup');
    if (!relations.length && !rollups.length) return row;
    const fields = { ...row.fields };
    const fieldTypes = { ...row.fieldTypes };
    for (const name of relations) {
      fields[name] = relatedIds(row.fields[name]).map(sources.name).join(', ');
      fieldTypes[name] = 'text';
    }
    for (const name of rollups) {
      const rollup = parseRollup(row.fields[name]);
      const value =
        rollup &&
        sources.related &&
        rollupValue(rollup, sources.related(rollup.relation, rollup.of));
      // Hide the noise of adding decimals, as calculated cells do.
      fields[name] =
        value === undefined ? '' : String(Number(value.toPrecision(15)));
      fieldTypes[name] = 'number';
    }
    return { ...row, fields, fieldTypes, derived: [...relations, ...rollups] };
  });
}
