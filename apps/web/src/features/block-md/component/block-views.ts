import type { Field } from './block-data';
import type { OutlineBlock } from './block-outline';

import { type BlockRules, blockField, compileBlockRules } from './block-rules';

export type CardPosition = { x: number; y: number };
export type BlockViewRow = OutlineBlock & {
  tags: string[];
  fields: Record<string, string>;
  fieldTypes?: Record<string, Field['type']>;
  position?: CardPosition;
  calculations?: Record<string, number | null>;
  /** Properties shown as a value worked out from other blocks, which cannot
   * be written back. */
  derived?: readonly string[];
  /** The document of a row read from another document. */
  source?: { documentId: string; documentName: string };
};

/**
 * Every layout a view can show its rows in, in the order they are offered.
 * `board` is the spatial whiteboard; `kanban` is the board of columns. Saved
 * views store the id, so ids never change meaning.
 */
export const BLOCK_LAYOUTS = [
  'table',
  'gallery',
  'kanban',
  'outline',
  'calendar',
  'timeline',
  'graph',
  'board',
  'lanes',
  'mindmap',
  'pivot',
  'map',
] as const;
export type BlockLayout = (typeof BLOCK_LAYOUTS)[number];

/** Layouts whose arrangement is the document's own order and nesting, or
 * saved card positions or places, so they neither sort nor group. */
export const SOURCE_ORDER_LAYOUTS: ReadonlySet<BlockLayout> = new Set([
  'outline',
  'graph',
  'board',
  'lanes',
  'mindmap',
  'pivot',
  'map',
]);

export type BlockViewConfig = {
  layout: BlockLayout;
  /** `workspace` reads blocks from every document the reader can open. */
  scope?: 'workspace';
  query: string;
  tag: string;
  group: string;
  sort: string;
  descending: boolean;
  rules?: BlockRules;
  /** The date property calendar and timeline place blocks by. */
  date?: string;
  /** The date property a timeline bar ends on. */
  end?: string;
  /** The property a pivot table's columns are values of; rows use `group`. */
  columns?: string;
  /** The number property a pivot table sums; without it, it counts. */
  measure?: string;
  /** The location property a map places blocks by. */
  place?: string;
};

/**
 * Whether the view reads blocks from every document. Links are stored in the
 * document that holds them and the search service does not return them, so a
 * graph always shows the open document.
 */
export function readsWorkspace(
  config: Pick<BlockViewConfig, 'layout' | 'scope'> | undefined
) {
  return config?.scope === 'workspace' && config.layout !== 'graph';
}

export function defaultBlockViewConfig(): BlockViewConfig {
  return {
    layout: 'table',
    query: '',
    tag: '',
    group: '',
    sort: '',
    descending: false,
  };
}

export function projectBlocks(
  rows: readonly BlockViewRow[],
  config: BlockViewConfig,
  locale: string
) {
  const terms = config.query
    .trim()
    .toLocaleLowerCase(locale)
    .split(/\s+/)
    .filter(Boolean);
  const applyRules = compileBlockRules(config.rules, locale);
  const visible: BlockViewRow[] = [];
  for (const row of rows) {
    if (config.tag && !row.tags.includes(config.tag)) continue;
    const next = applyRules(row);
    if (!next) continue;
    if (terms.length) {
      const text = [
        row.searchText ?? row.text,
        ...row.tags,
        ...Object.keys(row.fields),
        ...Object.values(row.fields),
      ]
        .join(' ')
        .toLocaleLowerCase(locale);
      if (!terms.every((term) => text.includes(term))) continue;
    }
    visible.push(next);
  }

  const groups = new Map<string, BlockViewRow[]>();
  if (SOURCE_ORDER_LAYOUTS.has(config.layout)) return { visible, groups };
  if (config.sort) {
    const collator = new Intl.Collator(locale, {
      numeric: true,
      sensitivity: 'base',
    });
    // A field can have different types under different tags. Use one
    // comparator for the whole column to keep the result transitive.
    const field = config.sort.startsWith('field:') ? config.sort.slice(6) : '';
    const numeric =
      config.sort.startsWith('calc:') ||
      (!!field &&
        visible.every(
          (row) =>
            !blockField(row, config.sort) ||
            (row.fieldTypes?.[field] === 'number' &&
              Number.isFinite(Number(row.fields[field])))
        ));
    visible.sort((a, b) => {
      const left = blockField(a, config.sort);
      const right = blockField(b, config.sort);
      if (!left || !right) return Number(!left) - Number(!right);
      const order = numeric
        ? Number(left) - Number(right)
        : collator.compare(left, right);
      return config.descending ? -order : order;
    });
  }
  for (const row of visible) {
    const key = blockField(row, config.group);
    const existing = groups.get(key);
    if (existing) existing.push(row);
    else groups.set(key, [row]);
  }
  return { visible, groups };
}

export const CARD_WIDTH = 240;
export const CARD_HEIGHT = 176;
const GAP = 24;
const PITCH_X = CARD_WIDTH + GAP;
const PITCH_Y = CARD_HEIGHT + GAP;
const COLUMNS = 4;

function coordinate(value: number) {
  return Math.round(Math.max(0, Math.min(1_000_000, value)));
}

export function offsetCard(
  point: CardPosition,
  dx: number,
  dy: number
): CardPosition {
  return { x: coordinate(point.x + dx), y: coordinate(point.y + dy) };
}

// Lay out the full document before filtering. Reserve every grid cell touched
// by an explicitly placed card so unplaced cards never cover a moved one.
export function placeBlockCards(rows: readonly BlockViewRow[]) {
  const positions = new Map<string, CardPosition>();
  const occupied = new Set<number>();
  let width = 0;
  let height = 0;
  function place(key: string, point: CardPosition) {
    positions.set(key, point);
    width = Math.max(width, point.x + PITCH_X);
    height = Math.max(height, point.y + PITCH_Y);
  }
  for (const { key, position } of rows) {
    if (
      !position ||
      !Number.isFinite(position.x) ||
      !Number.isFinite(position.y)
    )
      continue;
    const point = offsetCard(position, 0, 0);
    place(key, point);
    const lastX = Math.min(
      COLUMNS - 1,
      Math.floor((point.x + CARD_WIDTH - GAP - 1) / PITCH_X)
    );
    const lastY = Math.floor((point.y + CARD_HEIGHT - GAP - 1) / PITCH_Y);
    for (let y = Math.floor(point.y / PITCH_Y); y <= lastY; y++) {
      for (let x = Math.floor(point.x / PITCH_X); x <= lastX; x++) {
        occupied.add(y * COLUMNS + x);
      }
    }
  }
  let slot = 0;
  for (const row of rows) {
    if (positions.has(row.key)) continue;
    while (occupied.has(slot)) slot++;
    place(row.key, {
      x: GAP + (slot % COLUMNS) * PITCH_X,
      y: GAP + Math.floor(slot / COLUMNS) * PITCH_Y,
    });
    slot++;
  }
  return { positions, width, height };
}
