import {
  $writeBoardElement,
  boardElementKey,
  readRecords,
} from '@core/component/LexicalMarkdown/collaboration/workspace-state';
import { deepEqual } from '@core/util/compareUtils';
import { $getRoot } from 'lexical';
import { z } from 'zod';
import {
  type BlockViewRow,
  CARD_HEIGHT,
  CARD_WIDTH,
  type CardPosition,
  offsetCard,
} from './block-views';

export const MAX_BOARD_ELEMENTS = 500;
export const MIN_ELEMENT_SIZE = 64;
export const BOARD_COLORS = [
  'gray',
  'red',
  'orange',
  'yellow',
  'green',
  'blue',
  'purple',
] as const;
export type BoardColor = (typeof BOARD_COLORS)[number];

const id = z.string().min(1).max(80);
const coordinate = z.number().int().min(0).max(1_000_000);
const length = z.number().int().min(MIN_ELEMENT_SIZE).max(20_000);
const box = { x: coordinate, y: coordinate, width: length, height: length };
/** An arrow's end: a block's card, or another element of the board. */
const end = z.strictObject({
  type: z.enum(['block', 'element']),
  id: z.string().min(1).max(128),
});
const element = z.discriminatedUnion('kind', [
  z.strictObject({
    kind: z.literal('section'),
    id,
    ...box,
    title: z.string().max(200),
    color: z.enum(BOARD_COLORS),
  }),
  z.strictObject({
    kind: z.literal('arrow'),
    id,
    from: end,
    to: end,
    label: z.string().max(200),
  }),
  z.strictObject({
    kind: z.literal('image'),
    id,
    ...box,
    /** `dss` is a file in the library, `sfs` one uploaded for this board. */
    source: z.enum(['dss', 'sfs']),
    file: z.string().min(1).max(256),
    alt: z.string().max(200),
  }),
  z.strictObject({
    kind: z.literal('board'),
    id,
    ...box,
    /** A document of its own, so it can sit on many boards. Its name is not
     * stored: a reader of this board may not have access to it. */
    documentId: z.string().min(1).max(128),
    fileType: z.string().min(1).max(40),
  }),
]);

export type BoardElement = z.infer<typeof element>;
export type BoardArrow = Extract<BoardElement, { kind: 'arrow' }>;
export type BoardBox = Exclude<BoardElement, BoardArrow>;
export type BoardSection = Extract<BoardElement, { kind: 'section' }>;
export type ArrowEnd = BoardArrow['from'];
export type Rect = { x: number; y: number; width: number; height: number };

/** One change to a board: each element is added (no `before`), replaced, or
 * removed (no `value`), and cards move with the section that holds them. */
export type BoardChange = {
  kind: 'board';
  elements: { before?: BoardElement; value?: BoardElement }[];
  cards?: { row: BlockViewRow; value: CardPosition }[];
};

// One unreadable record, such as one a newer version saved, must not hide
// the rest of the board.
export function $readBoardElements(): BoardElement[] {
  const bag = $getRoot().exportJSON().$ ?? {};
  const elements: BoardElement[] = [];
  for (const key of Object.keys(bag).sort()) {
    if (!key.startsWith('blockBoard-')) continue;
    const value = readRecords({ [key]: bag[key] }, 'blockBoard')?.[0];
    const parsed = element.safeParse(value).data;
    if (parsed && boardElementKey(parsed.id) === key) elements.push(parsed);
  }
  return elements;
}

/** Applies every change, or none when one is invalid or stale. */
export function $changeBoardElements(changes: BoardChange['elements']) {
  const stored = $readBoardElements();
  const current = new Map(stored.map((item) => [item.id, item]));
  const writes: { id: string; value?: BoardElement }[] = [];
  const seen = new Set<string>();
  let added = 0;
  for (const { before, value } of changes) {
    const key = before?.id ?? value?.id;
    if (!key || (before && value && before.id !== value.id) || seen.has(key))
      return false;
    seen.add(key);
    if (!deepEqual(current.get(key), before)) return false;
    if (!value) {
      writes.push({ id: key });
      added--;
      continue;
    }
    const parsed = element.safeParse(value).data;
    if (!parsed) return false;
    if (!before) added++;
    writes.push({ id: key, value: parsed });
  }
  if (added > 0 && stored.length + added > MAX_BOARD_ELEMENTS) return false;
  for (const write of writes) $writeBoardElement(write.id, write.value);
  return true;
}

/** Removing an element also removes the arrows that end on it. */
export function removeElement(
  elements: readonly BoardElement[],
  target: BoardElement
): BoardChange {
  const attached = elements.filter(
    (item) =>
      item.kind === 'arrow' &&
      item.id !== target.id &&
      [item.from, item.to].some(
        (point) => point.type === 'element' && point.id === target.id
      )
  );
  return {
    kind: 'board',
    elements: [target, ...attached].map((before) => ({ before })),
  };
}

export function endKey(point: ArrowEnd) {
  return `${point.type}:${point.id}`;
}

export function cardRect(point: CardPosition): Rect {
  return { ...point, width: CARD_WIDTH, height: CARD_HEIGHT };
}

export function isBox(item: BoardElement): item is BoardBox {
  return item.kind !== 'arrow';
}

/** From the bottom up: larger sections go beneath the ones inside them. */
export function stackBoxes(boxes: readonly BoardBox[]): BoardBox[] {
  return [...boxes].sort(
    (a, b) =>
      Number(b.kind === 'section') - Number(a.kind === 'section') ||
      b.width * b.height - a.width * a.height
  );
}

function holds(section: Rect, item: Rect) {
  const x = item.x + item.width / 2;
  const y = item.y + item.height / 2;
  return (
    x >= section.x &&
    x <= section.x + section.width &&
    y >= section.y &&
    y <= section.y + section.height
  );
}

export type SectionContents = { rows: BlockViewRow[]; elements: BoardBox[] };

/** What a section groups: cards and elements whose center is inside it. A
 * section holds only smaller sections, so two never hold each other. */
export function sectionContents(
  section: BoardSection,
  rows: readonly BlockViewRow[],
  positions: ReadonlyMap<string, CardPosition>,
  elements: readonly BoardElement[]
): SectionContents {
  const area = section.width * section.height;
  return {
    rows: rows.filter((row) => {
      const point = row.id && positions.get(row.key);
      return point && holds(section, cardRect(point));
    }),
    elements: elements.filter(
      (item): item is BoardBox =>
        item.kind !== 'arrow' &&
        item.id !== section.id &&
        holds(section, item) &&
        (item.kind !== 'section' || item.width * item.height < area)
    ),
  };
}

/** Moves an element, and with a section everything it groups. The offset is
 * clamped once for the whole group so nothing shifts relative to the rest at
 * the board's edge. */
export function moveElement(
  target: BoardBox,
  contents: SectionContents,
  positions: ReadonlyMap<string, CardPosition>,
  offset: CardPosition
): BoardChange {
  const { x: dx, y: dy } = groupOffset(target, contents, positions, offset);
  const moved = [target, ...contents.elements];
  return {
    kind: 'board',
    elements: moved.map((before) => ({
      before,
      value: { ...before, ...offsetCard(before, dx, dy) },
    })),
    cards: contents.rows.flatMap((row) => {
      const point = positions.get(row.key);
      return point ? [{ row, value: offsetCard(point, dx, dy) }] : [];
    }),
  };
}

export function groupOffset(
  target: BoardBox,
  contents: SectionContents,
  positions: ReadonlyMap<string, CardPosition>,
  offset: CardPosition
): CardPosition {
  let left = target.x;
  let top = target.y;
  for (const item of contents.elements) {
    left = Math.min(left, item.x);
    top = Math.min(top, item.y);
  }
  for (const row of contents.rows) {
    const point = positions.get(row.key);
    if (!point) continue;
    left = Math.min(left, point.x);
    top = Math.min(top, point.y);
  }
  return {
    x: Math.round(Math.max(-left, offset.x)),
    y: Math.round(Math.max(-top, offset.y)),
  };
}

/** Cards a section has just taken in keep the place they are shown at.
 * Without a saved place, moving an unrelated card would reflow them out. */
export function pinCards(
  rows: readonly BlockViewRow[],
  positions: ReadonlyMap<string, CardPosition>
): NonNullable<BoardChange['cards']> {
  return rows.flatMap((row) => {
    const value = positions.get(row.key);
    return !row.position && value ? [{ row, value }] : [];
  });
}

export function resizeElement(
  target: BoardBox,
  dx: number,
  dy: number
): BoardBox {
  const size = (value: number) =>
    Math.round(Math.max(MIN_ELEMENT_SIZE, Math.min(20_000, value)));
  if (target.kind === 'image') {
    // An image keeps its proportions, following the longer pull.
    const pulled = Math.max(
      (target.width + dx) / target.width,
      (target.height + dy) / target.height
    );
    const smallest = MIN_ELEMENT_SIZE / Math.min(target.width, target.height);
    const largest = 20_000 / Math.max(target.width, target.height);
    const scale = Math.min(largest, Math.max(smallest, pulled));
    return {
      ...target,
      width: size(target.width * scale),
      height: size(target.height * scale),
    };
  }
  return {
    ...target,
    width: size(target.width + dx),
    height: size(target.height + dy),
  };
}

/** Where an arrow runs: between the facing edges of its two ends, with its
 * caption at the middle. Ends that overlap have no line, only a caption. */
export function arrowLine(from: Rect, to: Rect) {
  const a = { x: from.x + from.width / 2, y: from.y + from.height / 2 };
  const b = { x: to.x + to.width / 2, y: to.y + to.height / 2 };
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const reach = (rect: Rect) =>
    1 /
    Math.max(
      Math.abs(dx) / (rect.width / 2),
      Math.abs(dy) / (rect.height / 2),
      Number.EPSILON
    );
  const start = reach(from);
  const finish = 1 - reach(to);
  const distance = Math.hypot(dx, dy);
  if (!distance || finish - start <= 0)
    return { path: '', label: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } };
  const p = { x: a.x + dx * start, y: a.y + dy * start };
  const q = { x: a.x + dx * finish, y: a.y + dy * finish };
  const head = Math.min(10, (finish - start) * distance);
  const u = (dx / distance) * head;
  const v = (dy / distance) * head;
  const point = (x: number, y: number) =>
    `${Math.round(x * 10) / 10} ${Math.round(y * 10) / 10}`;
  return {
    path:
      `M${point(p.x, p.y)}L${point(q.x, q.y)}` +
      `M${point(q.x - u + v / 2, q.y - v - u / 2)}L${point(q.x, q.y)}` +
      `L${point(q.x - u - v / 2, q.y - v + u / 2)}`,
    label: { x: (p.x + q.x) / 2, y: (p.y + q.y) / 2 },
  };
}
