import {
  type Camera,
  connectorHead,
  connectorPath,
  enclosing,
  fitImageCamera,
  type Point,
  worldToScreen,
} from '@rox-one/graphics';
import type { FlowLayout } from './types';

export const WIDTH = 220;
export const HEIGHT = 104;
export type Port = { id: string; side: 'input' | 'output' };
export type Change =
  | { kind: 'order'; before: readonly string[]; after: readonly string[] }
  | { kind: 'move'; before: FlowLayout; after: FlowLayout };

export function sameOrder(a: readonly string[], b: readonly string[]) {
  return a.length === b.length && a.every((id, index) => id === b[index]);
}

export function sameLayout(a: FlowLayout, b: FlowLayout) {
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length &&
    keys.every(
      (id) =>
        Object.hasOwn(b, id) && a[id]?.x === b[id]?.x && a[id]?.y === b[id]?.y
    )
  );
}

/** A connection replaces the predecessor of the input node. The remaining
 * chain keeps its relative order, including the former successors. */
export function connectOrder(ids: readonly string[], a: Port, b: Port) {
  if (
    a.id === b.id ||
    a.side === b.side ||
    !ids.includes(a.id) ||
    !ids.includes(b.id) ||
    new Set(ids).size !== ids.length
  )
    return;
  const output = a.side === 'output' ? a.id : b.id;
  const input = a.side === 'input' ? a.id : b.id;
  const next = ids.filter((id) => id !== input);
  next.splice(next.indexOf(output) + 1, 0, input);
  return next;
}

export function stepOrder(ids: readonly string[], id: string, by: -1 | 1) {
  const from = ids.indexOf(id);
  const to = from + by;
  if (from < 0 || to < 0 || to >= ids.length) return;
  const next = [...ids];
  next.splice(from, 1);
  next.splice(to, 0, id);
  return next;
}

/** Coordinates belong to stable node IDs, never to list offsets. Only fill
 * absent positions. A new card must not cover a manually positioned card. */
export function resolveLayout(
  ids: readonly string[],
  layout: FlowLayout,
  vertical: boolean
) {
  const placed = new Map<string, Point>();
  for (const id of ids) {
    const point = layout[id];
    if (
      Object.hasOwn(layout, id) &&
      point &&
      Number.isFinite(point.x) &&
      Number.isFinite(point.y)
    )
      placed.set(id, { x: point.x, y: point.y });
  }
  let slot = 0;
  for (const id of ids) {
    if (placed.has(id)) continue;
    for (;;) {
      const point = vertical
        ? { x: 0, y: slot * (HEIGHT + 64) }
        : { x: slot * (WIDTH + 76), y: 0 };
      slot++;
      const covered = [...placed.values()].some(
        (p) =>
          Math.abs(p.x - point.x) < WIDTH + 28 &&
          Math.abs(p.y - point.y) < HEIGHT + 28
      );
      if (covered) continue;
      placed.set(id, point);
      break;
    }
  }
  return placed;
}

type Size = { width: number; height: number };

export function fitCards(
  positions: ReadonlyMap<string, Point>,
  viewport: Size
): Camera {
  const box = enclosing(
    [...positions.values()].flatMap((p) => [
      { x: p.x - 18, y: p.y - 18 },
      { x: p.x + WIDTH + 18, y: p.y + HEIGHT + 18 },
    ])
  );
  const camera = fitImageCamera(box, viewport);
  return {
    x: camera.x - box.x * camera.scale,
    y: camera.y - box.y * camera.scale,
    scale: camera.scale,
  };
}

export function reveal(camera: Camera, point: Point, viewport: Size) {
  const p = worldToScreen(camera, point);
  if (
    camera.scale >= 0.75 &&
    p.x >= 16 &&
    p.y >= 16 &&
    p.x + WIDTH * camera.scale <= viewport.width - 16 &&
    p.y + HEIGHT * camera.scale <= viewport.height - 16
  )
    return camera;
  const scale = Math.min(
    Math.max(0.85, camera.scale),
    viewport.width / (WIDTH + 36),
    viewport.height / (HEIGHT + 36)
  );
  return {
    x: viewport.width / 2 - (point.x + WIDTH / 2) * scale,
    y: viewport.height / 2 - (point.y + HEIGHT / 2) * scale,
    scale,
  };
}

export function portPoint(point: Point, side: Port['side'], vertical: boolean) {
  const end = side === 'output';
  if (vertical)
    return { x: point.x + WIDTH / 2, y: point.y + (end ? HEIGHT : 0) };
  return { x: point.x + (end ? WIDTH : 0), y: point.y + HEIGHT / 2 };
}

export function linkPath(
  start: Point,
  end: Point,
  vertical: boolean,
  detour: boolean
) {
  const outward = vertical ? { x: 0, y: 1 } : { x: 1, y: 0 };
  const inward = { x: -outward.x, y: -outward.y };
  const anchor = { x: end.x + 10 * inward.x, y: end.y + 10 * inward.y };
  const head = connectorHead(anchor, inward, 'arrow-filled').path;
  if (!detour) {
    const curve = connectorPath(
      { point: start, direction: outward },
      { point: anchor, direction: inward },
      'smooth'
    );
    return { path: curve.path, head };
  }
  // A reversed chain or a skipped card needs a lane outside of the card faces.
  const x = Math.max(start.x, end.x) + WIDTH / 2 + 24;
  const y = Math.max(start.y, end.y) + HEIGHT / 2 + 24;
  const path = vertical
    ? `M ${start.x} ${start.y} v 26 H ${x} V ${end.y - 26} H ${end.x} V ${anchor.y}`
    : `M ${start.x} ${start.y} h 26 V ${y} H ${end.x - 26} V ${end.y} H ${anchor.x}`;
  return { path, head };
}
