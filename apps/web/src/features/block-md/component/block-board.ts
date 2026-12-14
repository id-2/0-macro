import type { BlockEdge } from './block-references';
import {
  type BlockViewRow,
  CARD_HEIGHT,
  CARD_WIDTH,
  type CardPosition,
} from './block-views';

type Window = { left: number; top: number; right: number; bottom: number };

// The cards can overlap or move off the grid in either direction. Window
// their actual rectangles, retaining keyboard focus and pointer capture.
export function cardsInWindow(
  rows: readonly BlockViewRow[],
  positions: ReadonlyMap<string, CardPosition>,
  bounds: Window,
  focused?: string,
  dragged?: string
) {
  return rows.filter(({ key }) => {
    if (key === focused || key === dragged) return true;
    const point = positions.get(key);
    return (
      point &&
      point.x + CARD_WIDTH >= bounds.left &&
      point.y + CARD_HEIGHT >= bounds.top &&
      point.x <= bounds.right &&
      point.y <= bounds.bottom
    );
  });
}

// Resolve against the filtered result, not just mounted cards. A link can
// cross the viewport even if both its endpoints are far outside it.
export function boardConnections(
  rows: readonly BlockViewRow[],
  edges: readonly BlockEdge[]
) {
  if (!edges.length) return [];
  const keys = new Map<string, string>();
  for (const row of rows) {
    if (row.id) keys.set(row.id, row.key);
  }
  const connections = [];
  for (const edge of edges) {
    const from = keys.get(edge.source);
    const to = keys.get(edge.target);
    if (from && to && from !== to) connections.push({ from, to });
  }
  return connections;
}

// Intersect the center line with each card edge. Skip overlaps rather
// than drawing a backwards arrow. One path keeps dense graphs out of the DOM.
export function connectorPath(
  connections: ReturnType<typeof boardConnections>,
  positions: ReadonlyMap<string, CardPosition>,
  bounds: Window,
  drag?: { key: string; point: CardPosition }
) {
  const point = (key: string) =>
    drag?.key === key ? drag.point : positions.get(key);
  const w = CARD_WIDTH / 2;
  const h = CARD_HEIGHT / 2;
  let path = '';
  for (const { from, to } of connections) {
    const a = point(from);
    const b = point(to);
    if (
      !a ||
      !b ||
      Math.max(a.x, b.x) + w < bounds.left ||
      Math.min(a.x, b.x) + w > bounds.right ||
      Math.max(a.y, b.y) + h < bounds.top ||
      Math.min(a.y, b.y) + h > bounds.bottom
    )
      continue;
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    // Long straight lines through a grid would appear to connect every card
    // in the same row or column. Route them along the adjacent gutter.
    if (dx === 0 && Math.abs(dy) > 2 * CARD_HEIGHT) {
      path += `M${a.x + CARD_WIDTH + 2} ${a.y + h}h10v${dy}h-10m7 -3.5l-7 3.5 7 3.5`;
      continue;
    }
    if (dy === 0 && Math.abs(dx) > 2 * CARD_WIDTH) {
      path += `M${a.x + w} ${a.y + CARD_HEIGHT + 2}v10h${dx}v-10m-3.5 7l3.5 -7 3.5 7`;
      continue;
    }
    const scale = Math.max(Math.abs(dx) / w, Math.abs(dy) / h);
    if (scale <= 2) continue;
    const distance = Math.hypot(dx, dy);
    const inset = 1 / scale + 2 / distance;
    if (inset >= 0.5) continue;
    const x = b.x + w - dx * inset;
    const y = b.y + h - dy * inset;
    const head = Math.min(7, distance * (1 - 2 * inset)) / distance;
    const u = dx * head;
    const v = dy * head;
    path += `M${a.x + w + dx * inset} ${a.y + h + dy * inset}L${x} ${y}`;
    path += `m${-u + v / 2} ${-v - u / 2}L${x} ${y}l${-u - v / 2} ${-v + u / 2}`;
  }
  return path;
}
