import { compileArithmetic } from '@app/lib/utils/arithmetic';
import { z } from 'zod';
import type { BlockViewRow } from './block-views';

export const OPERATORS = [
  'contains',
  'equals',
  'gt',
  'lt',
  'empty',
  'present',
] as const;
export const MAX_FORMULAS = 8;
export const MAX_CONDITIONS = 12;
export const rulesSchema = z
  .strictObject({
    match: z.enum(['all', 'any']),
    formulas: z
      .array(
        z.strictObject({
          name: z.string().trim().min(1).max(80),
          expression: z
            .string()
            .max(256)
            .refine((text) => !!compileArithmetic(text, true)),
        })
      )
      .max(MAX_FORMULAS),
    conditions: z
      .array(
        z.strictObject({
          column: z.string().min(1).max(96),
          op: z.enum(OPERATORS),
          value: z.string().max(256),
        })
      )
      .max(MAX_CONDITIONS),
  })
  .refine(({ formulas, conditions }) => {
    const names = new Set(formulas.map((f) => f.name));
    return (
      names.size === formulas.length &&
      conditions.every(({ column, op, value }) => {
        const valid =
          column === 'text' ||
          column === 'tag' ||
          (column.startsWith('field:') && column.length > 6) ||
          (column.startsWith('calc:') && names.has(column.slice(5)));
        if (!valid || op === 'empty' || op === 'present') return valid;
        if (!value.trim()) return false;
        if (column.startsWith('calc:') && op !== 'contains')
          return numeric(value) !== undefined;
        if (column === 'text' || column === 'tag')
          return op !== 'lt' && op !== 'gt';
        return (
          (op !== 'gt' && op !== 'lt') ||
          numeric(value) !== undefined ||
          validDay(value)
        );
      })
    );
  });
export type BlockRules = z.infer<typeof rulesSchema>;
type Condition = BlockRules['conditions'][number];

export function numeric(value: string) {
  if (!/^[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?$/i.test(value)) return;
  const n = Number(value);
  return Number.isFinite(n) ? n : undefined;
}
export function validDay(day: string) {
  if (!/^\d{4}-\d\d-\d\d$/.test(day)) return false;
  const time = new Date(day);
  return (
    Number.isFinite(time.valueOf()) && time.toISOString().slice(0, 10) === day
  );
}

// A missing property may return on another block. Retain its saved condition,
// but validate comparisons against the types currently present in the document.
export function conditionsMatchFields(
  rules: BlockRules,
  rows: readonly Pick<BlockViewRow, 'fields' | 'fieldTypes'>[]
) {
  const types = new Map<string, Set<string>>();
  for (const row of rows) {
    for (const name of Object.keys(row.fields)) {
      const known = types.get(name) ?? new Set<string>();
      known.add(row.fieldTypes?.[name] ?? 'text');
      types.set(name, known);
    }
  }
  return rules.conditions.every(({ column, op, value }) => {
    if (
      !column.startsWith('field:') ||
      op === 'empty' ||
      op === 'present' ||
      op === 'contains'
    )
      return true;
    const known = types.get(column.slice(6));
    if (!known) return true;
    return [...known].some((type) => {
      if (type === 'number') return numeric(value) !== undefined;
      if (type === 'date') return validDay(value);
      if (op !== 'equals') return false;
      return type !== 'checkbox' || value === 'true' || value === 'false';
    });
  });
}

export function blockField(row: BlockViewRow, column: string): string {
  if (column === 'text') return row.text;
  if (column === 'tag') return row.tags[0] ?? '';
  if (column.startsWith('calc:')) {
    const key = column.slice(5);
    if (!row.calculations || !Object.hasOwn(row.calculations, key)) return '';
    const n = row.calculations[key];
    return n == null ? '' : String(n);
  }
  if (!column.startsWith('field:')) return '';
  const key = column.slice(6);
  return Object.hasOwn(row.fields, key) ? row.fields[key] : '';
}

function matches(
  row: BlockViewRow,
  { column, op, value }: Condition,
  locale: string
) {
  const raw =
    column === 'text' ? (row.searchText ?? row.text) : blockField(row, column);
  if (op === 'empty') return !raw;
  if (op === 'present') return !!raw;
  if (!raw) return false;
  if (op === 'contains')
    return raw
      .toLocaleLowerCase(locale)
      .includes(value.toLocaleLowerCase(locale));
  const type = column.startsWith('field:')
    ? row.fieldTypes?.[column.slice(6)]
    : undefined;
  if (type === 'number' || column.startsWith('calc:')) {
    const a = numeric(raw);
    const b = numeric(value);
    if (a === undefined || b === undefined) return false;
    if (op === 'gt') return a > b;
    if (op === 'lt') return a < b;
    return a === b;
  }
  if (op === 'equals')
    return raw.toLocaleLowerCase(locale) === value.toLocaleLowerCase(locale);
  if (type !== 'date' || !validDay(raw) || !validDay(value)) return false;
  return op === 'gt' ? raw > value : raw < value;
}

// Calculated cells never shadow or mutate the fields used to edit the block.
// They can only refer to original numerical fields, so there are no cycles.
export function compileBlockRules(
  rules: BlockRules | undefined,
  locale: string
) {
  const formulas = rules?.formulas.map(({ name, expression }) => ({
    name,
    compute: compileArithmetic(expression, true),
  }));
  return (row: BlockViewRow): BlockViewRow | undefined => {
    let result = row;
    if (formulas?.length) {
      const field = (name: string) => {
        if (
          !Object.hasOwn(row.fields, name) ||
          row.fieldTypes?.[name] !== 'number'
        )
          return;
        return numeric(row.fields[name]);
      };
      const calculations = Object.fromEntries(
        formulas.map(({ name, compute }) => {
          const n = compute?.(field);
          // Filter and group on the same 15 significant digits shown in cells.
          const value = n == null ? null : Number(n.toPrecision(15));
          return [
            name,
            value !== null && Number.isFinite(value) ? value : null,
          ];
        })
      );
      result = { ...row, calculations };
    }
    if (!rules?.conditions.length) return result;
    const test = (condition: Condition) => matches(result, condition, locale);
    const visible =
      rules.match === 'any'
        ? rules.conditions.some(test)
        : rules.conditions.every(test);
    return visible ? result : undefined;
  };
}
