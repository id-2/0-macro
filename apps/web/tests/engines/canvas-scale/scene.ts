import {
  createScene,
  type GraphicsDocument,
  type GraphicsItem,
  type RichText,
  sortKeysBetween,
  translation,
} from '@rox-one/graphics';

/**
 * A board of many mixed nodes, the same on every run: labelled boxes and
 * ellipses, Markdown cards, code blocks holding Mermaid source, groups, and
 * connectors bound to both ends. Sizes are fixed rather than measured, so two
 * machines with different fonts open the same document.
 */

export const COLUMNS = 60;
export const CELL = { width: 360, height: 280 };
const CARD_WIDTH = 280;
/** Every this many nodes, the next `GROUP_SIZE` neighbours are one group. */
const GROUP_EVERY = 40;
const GROUP_SIZE = 4;

export type NodeKind = 'box' | 'ellipse' | 'markdown' | 'mermaid';

const KIND_BY_CELL: readonly NodeKind[] = [
  'box',
  'markdown',
  'box',
  'markdown',
  'ellipse',
  'markdown',
  'box',
  'mermaid',
  'box',
  'markdown',
];

const nodeKind = (index: number): NodeKind =>
  KIND_BY_CELL[index % KIND_BY_CELL.length]!;

const nodeNumber = (index: number) => String(index).padStart(4, '0');

export const nodeId = (index: number) => `node-${nodeNumber(index)}`;

const COLORS = ['#e8f1ff', '#e9f8ef', '#fff4dc', '#fdeaea', '#f1ecff'];

/** Stands for the node's number in a template's text. */
const NUMBER = '0000';

/** The text of each kind of node, as Markdown. */
export const NODE_MARKDOWN: Readonly<Record<NodeKind, string>> = {
  box: `**Step ${NUMBER}** checks the order and passes it on`,
  ellipse: `Decision ${NUMBER}`,
  markdown: [
    `## Card ${NUMBER}`,
    '',
    'A short note with **bold**, *italic* and `code` in one line.',
    '',
    '- first point of the list',
    '- second point, a little longer than the first',
    '- third point',
  ].join('\n'),
  mermaid: [
    '```mermaid',
    'flowchart LR',
    `  A${NUMBER}[Start] --> B{Valid?}`,
    '  B -->|yes| C[Save]',
    '  B -->|no| D[Reject]',
    '```',
  ].join('\n'),
};

export type LargeSceneCounts = {
  nodes: number;
  connectors: number;
  groups: number;
};

/** The board's document, and how many of each thing it holds. */
export function createLargeScene(
  nodes: number,
  /** Each kind's text as the canvas stores it, with `NUMBER` still in it. */
  content: Readonly<Record<NodeKind, RichText>>
): { document: GraphicsDocument; counts: LargeSceneCounts } {
  const connections: { from: number; to: number; down: boolean }[] = [];
  for (let index = 0; index < nodes; index++) {
    const lastInRow = index % COLUMNS === COLUMNS - 1;
    if (index % 2 === 0 && !lastInRow && index + 1 < nodes)
      connections.push({ from: index, to: index + 1, down: false });
    if (index % 3 === 0 && index + COLUMNS < nodes)
      connections.push({ from: index, to: index + COLUMNS, down: true });
  }
  const startsGroup = (index: number) =>
    index % GROUP_EVERY === 0 &&
    index + GROUP_SIZE <= nodes &&
    (index % COLUMNS) + GROUP_SIZE <= COLUMNS;
  const keys = sortKeysBetween(null, null, nodes * 2 + connections.length);
  let nextKey = 0;
  const items: GraphicsItem[] = [];
  let groups = 0;
  for (let index = 0; index < nodes; index++) {
    const origin = {
      x: (index % COLUMNS) * CELL.width,
      y: Math.floor(index / COLUMNS) * CELL.height,
    };
    const offset = index % GROUP_EVERY;
    const groupStart = index - offset;
    const grouped = offset < GROUP_SIZE && startsGroup(groupStart);
    if (grouped && offset === 0) {
      groups++;
      items.push({
        id: `group-${nodeNumber(index)}`,
        type: 'group',
        placement: { parentId: 'scene-root', sortKey: keys[nextKey++]! },
        transform: translation(origin.x, origin.y),
      });
    }
    const base = {
      id: nodeId(index),
      placement: {
        parentId: grouped ? `group-${nodeNumber(groupStart)}` : 'scene-root',
        sortKey: keys[nextKey++]!,
      },
      transform: grouped
        ? translation(offset * CELL.width, 0)
        : translation(origin.x, origin.y),
    };
    const kind = nodeKind(index);
    const text = content[kind].replaceAll(NUMBER, nodeNumber(index));
    if (kind === 'box' || kind === 'ellipse')
      items.push({
        ...base,
        type: kind === 'box' ? 'rectangle' : 'ellipse',
        appearance: {
          fill: COLORS[index % COLORS.length]!,
          stroke: '#445066',
          strokeWidth: 2,
          ...(kind === 'box' ? { cornerRadius: 12 } : {}),
        },
        geometry: {
          width: kind === 'box' ? 240 : 200,
          height: 120,
          label: {
            content: text,
            fontSize: 18,
            fontFamily: 'sans',
            height: kind === 'box' ? 49 : 25,
          },
        },
      });
    else
      items.push({
        ...base,
        type: 'text',
        appearance: { fill: 'transparent', stroke: '#1f2733' },
        geometry: {
          content: text,
          width: CARD_WIDTH,
          height: kind === 'markdown' ? 200 : 150,
          autoWidth: false,
          fontSize: 14,
          fontFamily: 'sans',
        },
      });
  }
  for (const { from, to, down } of connections)
    items.push({
      id: `edge-${nodeNumber(from)}-${nodeNumber(to)}`,
      type: 'connector',
      placement: { parentId: 'scene-root', sortKey: keys[nextKey++]! },
      transform: translation(0, 0),
      appearance: { fill: 'transparent', stroke: '#7a8699', strokeWidth: 2 },
      geometry: {
        start: {
          point: { x: 0, y: 0 },
          binding: {
            targetId: nodeId(from),
            anchor: down ? 'bottom' : 'right',
          },
        },
        end: {
          point: { x: 1, y: 1 },
          binding: { targetId: nodeId(to), anchor: down ? 'top' : 'left' },
        },
        route: from % 4 === 0 ? 'stepped' : 'straight',
        startHead: 'none',
        endHead: 'arrow',
      },
    });
  return {
    document: createScene(items),
    counts: { nodes, connectors: connections.length, groups },
  };
}
