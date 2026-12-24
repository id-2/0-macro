import type { BlockEdge } from './block-references';
import type { BlockViewRow, CardPosition } from './block-views';

/** The most blocks the graph lays out; the layout is quadratic in blocks. */
export const GRAPH_NODE_LIMIT = 200;
export const GRAPH_NODE_WIDTH = 160;
export const GRAPH_NODE_HEIGHT = 40;
const ITERATIONS = 120;

/**
 * The visible blocks that link to or from another visible block, and those
 * links by row key. Unlinked blocks are only counted.
 */
export function graphOf(
  rows: readonly BlockViewRow[],
  edges: readonly BlockEdge[]
) {
  const byId = new Map<string, string>();
  for (const row of rows) if (row.id) byId.set(row.id, row.key);
  const links: { from: string; to: string }[] = [];
  const linked = new Set<string>();
  const seen = new Set<string>();
  for (const { source, target } of edges) {
    const from = byId.get(source);
    const to = byId.get(target);
    if (!from || !to || from === to) continue;
    const id = `${from}\u0000${to}`;
    if (seen.has(id)) continue;
    seen.add(id);
    links.push({ from, to });
    linked.add(from);
    linked.add(to);
  }
  const nodes = rows
    .filter((row) => linked.has(row.key))
    .slice(0, GRAPH_NODE_LIMIT);
  const placed = new Set(nodes.map((row) => row.key));
  return {
    nodes,
    links: links.filter(({ from, to }) => placed.has(from) && placed.has(to)),
    unlinked: rows.length - linked.size,
    truncated: linked.size > nodes.length,
  };
}

/**
 * Node positions from a force-directed layout: linked blocks pull together,
 * every pair pushes apart. It starts from a circle in row order, so the same
 * graph always lands the same way. Positions are node top-left corners.
 */
export function graphLayout(
  keys: readonly string[],
  links: readonly { from: string; to: string }[]
) {
  const n = keys.length;
  const size = Math.max(480, Math.ceil(Math.sqrt(n) * 220));
  const ideal = size / Math.sqrt(Math.max(n, 1));
  const index = new Map(keys.map((key, i) => [key, i]));
  const x = new Float64Array(n);
  const y = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const angle = (2 * Math.PI * i) / Math.max(n, 1);
    x[i] = size / 2 + (size / 3) * Math.cos(angle);
    y[i] = size / 2 + (size / 3) * Math.sin(angle);
  }
  const dx = new Float64Array(n);
  const dy = new Float64Array(n);
  for (let step = 0; step < ITERATIONS && n > 1; step++) {
    dx.fill(0);
    dy.fill(0);
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const ox = x[i] - x[j];
        const oy = y[i] - y[j];
        const distance = Math.max(1, Math.hypot(ox, oy));
        const force = (ideal * ideal) / distance / distance;
        dx[i] += ox * force;
        dy[i] += oy * force;
        dx[j] -= ox * force;
        dy[j] -= oy * force;
      }
    }
    for (const { from, to } of links) {
      const i = index.get(from);
      const j = index.get(to);
      if (i === undefined || j === undefined) continue;
      const ox = x[i] - x[j];
      const oy = y[i] - y[j];
      const force = Math.hypot(ox, oy) / ideal;
      dx[i] -= ox * force;
      dy[i] -= oy * force;
      dx[j] += ox * force;
      dy[j] += oy * force;
    }
    // Cool linearly so late steps only settle the layout.
    const limit = (size / 10) * (1 - step / ITERATIONS);
    for (let i = 0; i < n; i++) {
      const length = Math.hypot(dx[i], dy[i]);
      if (!length) continue;
      const move = Math.min(length, limit) / length;
      x[i] = Math.min(size, Math.max(0, x[i] + dx[i] * move));
      y[i] = Math.min(size, Math.max(0, y[i] + dy[i] * move));
    }
  }
  const positions = new Map<string, CardPosition>();
  keys.forEach((key, i) =>
    positions.set(key, { x: Math.round(x[i]), y: Math.round(y[i]) })
  );
  return {
    positions,
    width: size + GRAPH_NODE_WIDTH,
    height: size + GRAPH_NODE_HEIGHT,
  };
}

/** Each link as a segment from the source's centre to the edge of the
 * target's box, so its arrowhead stays visible. */
export function graphSegments(
  links: readonly { from: string; to: string }[],
  positions: ReadonlyMap<string, CardPosition>
) {
  const w = GRAPH_NODE_WIDTH / 2;
  const h = GRAPH_NODE_HEIGHT / 2;
  const segments: { x1: number; y1: number; x2: number; y2: number }[] = [];
  for (const { from, to } of links) {
    const a = positions.get(from);
    const b = positions.get(to);
    if (!a || !b) continue;
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const scale = Math.min(
      dx ? w / Math.abs(dx) : Infinity,
      dy ? h / Math.abs(dy) : Infinity
    );
    // Overlapping boxes have no visible edge to point at.
    if (scale >= 1) continue;
    segments.push({
      x1: a.x + w,
      y1: a.y + h,
      x2: b.x + w - dx * scale,
      y2: b.y + h - dy * scale,
    });
  }
  return segments;
}
