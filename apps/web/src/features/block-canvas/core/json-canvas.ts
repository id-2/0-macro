import { isRecord } from './document-format';

/**
 * JSON Canvas interop (import only): the open `.canvas` format of note apps,
 * https://jsoncanvas.org/spec/1.0. It shares the extension and the `nodes` and
 * `edges` keys with our own version 1 files, so it is rewritten into that
 * shape and opened through the same migration.
 *
 * A card becomes a rectangle with its text on top. Linked files are named, not
 * embedded: they are paths into a folder this canvas was exported without.
 */

type Raw = Record<string, unknown>;
type Side = 'top' | 'right' | 'bottom' | 'left';
type Box = { x: number; y: number; width: number; height: number };

const SIDES: readonly unknown[] = ['top', 'right', 'bottom', 'left'];
const PRESET_COLORS: Record<string, string> = {
  '1': '#ef4444',
  '2': '#f97316',
  '3': '#eab308',
  '4': '#22c55e',
  '5': '#06b6d4',
  '6': '#a855f7',
};
/** Node types only our own files have. */
const OWN_TYPES = new Set([
  'shape',
  'pencil',
  'image',
  'video',
  'entitymention',
]);
const LINK_KEYS = new Set([
  'id',
  'type',
  'x',
  'y',
  'width',
  'height',
  'color',
  'url',
]);
const DEFAULT_STROKE = '#9ca3af';
const PADDING = 12;
const TEXT_SIZE = 16;
const LABEL_HEIGHT = 24;

const str = (value: unknown) => (typeof value === 'string' ? value : '');
const num = (value: unknown, fallback: number) =>
  typeof value === 'number' && Number.isFinite(value) ? value : fallback;
const records = (value: unknown): Raw[] =>
  Array.isArray(value) ? value.filter(isRecord) : [];

/** Whether a canvas file without a version is JSON Canvas and not ours. */
export function isJsonCanvas(value: unknown): value is Raw {
  if (!isRecord(value) || value.version !== undefined) return false;
  const nodes = records(value.nodes);
  const edges = records(value.edges);
  if (
    edges.some((edge) => 'from' in edge) ||
    nodes.some((node) => OWN_TYPES.has(str(node.type)))
  )
    return false;
  return (
    edges.some((edge) => 'fromNode' in edge) ||
    nodes.some(
      (node) =>
        node.type === 'group' ||
        // Both formats have links; ours carry fields of our own.
        (node.type === 'link' &&
          Object.keys(node).every((key) => LINK_KEYS.has(key))) ||
        // Our own files store a document id here, never a path.
        (node.type === 'file' && /[./]/.test(str(node.file)))
    )
  );
}

function stroke(color: unknown): string {
  const value = str(color);
  if (/^#[0-9a-f]{6}$/i.test(value)) return value;
  return Object.hasOwn(PRESET_COLORS, value)
    ? PRESET_COLORS[value]
    : DEFAULT_STROKE;
}

function cardText(node: Raw): string {
  switch (node.type) {
    case 'text':
      return str(node.text);
    case 'file':
      return str(node.file) + str(node.subpath);
    case 'link':
      return str(node.url);
    default:
      return str(node.label);
  }
}

/** The side of `from` that faces `to`, for an edge that names none. */
function facingSide(from: Box, to: Box): Side {
  const dx = to.x + to.width / 2 - (from.x + from.width / 2);
  const dy = to.y + to.height / 2 - (from.y + from.height / 2);
  if (Math.abs(dx) >= Math.abs(dy)) return dx >= 0 ? 'right' : 'left';
  return dy >= 0 ? 'bottom' : 'top';
}

/** The same canvas as a version 1 file. */
export function jsonCanvasToLegacy(source: Raw): Raw {
  const boxes = new Map<string, Box>();
  const nodes: Raw[] = [];
  const edges: Raw[] = [];
  const used = new Set(
    [...records(source.nodes), ...records(source.edges)].map((item) =>
      str(item.id)
    )
  );
  const textId = (id: string) => {
    let candidate = `${id}-text`;
    while (used.has(candidate)) candidate = `_${candidate}`;
    used.add(candidate);
    return candidate;
  };

  records(source.nodes).forEach((node, index) => {
    const id = str(node.id);
    if (!id || boxes.has(id)) return;
    const box = {
      x: num(node.x, 0),
      y: num(node.y, 0),
      width: Math.max(1, num(node.width, 250)),
      height: Math.max(1, num(node.height, 60)),
    };
    boxes.set(id, box);
    // Groups lie under everything they surround.
    const group = node.type === 'group';
    const layer = group ? 0 : 1;
    nodes.push({
      id,
      type: 'shape',
      shape: 'rectangle',
      ...box,
      layer,
      sortOrder: index,
      style: {
        fillColor: 'transparent',
        strokeColor: stroke(node.color),
        cornerRadius: 8,
      },
    });
    const text = cardText(node);
    if (!text.trim()) return;
    nodes.push({
      id: textId(id),
      type: 'text',
      text,
      x: box.x + PADDING,
      y: box.y + PADDING,
      width: Math.max(1, box.width - PADDING * 2),
      height: group ? LABEL_HEIGHT : Math.max(1, box.height - PADDING * 2),
      layer,
      sortOrder: index + 0.5,
      style: { textSize: TEXT_SIZE },
    });
  });

  records(source.edges).forEach((edge, index) => {
    const id = str(edge.id);
    const from = boxes.get(str(edge.fromNode));
    const to = boxes.get(str(edge.toNode));
    // An edge to a missing card has nowhere to go; the original file keeps it.
    if (!id || boxes.has(id) || !from || !to) return;
    const side = (value: unknown, own: Box, other: Box) =>
      SIDES.includes(value) ? (value as Side) : facingSide(own, other);
    edges.push({
      id,
      from: {
        type: 'connected',
        node: str(edge.fromNode),
        side: side(edge.fromSide, from, to),
      },
      to: {
        type: 'connected',
        node: str(edge.toNode),
        side: side(edge.toSide, to, from),
      },
      style: {
        strokeColor: stroke(edge.color),
        fromEndStyle: edge.fromEnd === 'arrow' ? 'arrow' : 'none',
        toEndStyle: edge.toEnd === 'none' ? 'none' : 'arrow',
        connectionStyle: 'smooth',
      },
    });
    const label = str(edge.label);
    if (!label.trim()) return;
    const width = Math.max(40, label.length * TEXT_SIZE * 0.6);
    nodes.push({
      id: textId(id),
      type: 'text',
      text: label,
      x: (from.x + from.width / 2 + to.x + to.width / 2 - width) / 2,
      y: (from.y + from.height / 2 + to.y + to.height / 2 - LABEL_HEIGHT) / 2,
      width,
      height: LABEL_HEIGHT,
      layer: 2,
      sortOrder: index,
      style: { textSize: TEXT_SIZE },
    });
  });

  return { nodes, edges };
}
