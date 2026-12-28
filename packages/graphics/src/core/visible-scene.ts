import { screenToWorld } from './camera';
import type { Bounds, Camera, GraphicsDocument } from './model';
import { children } from './ordering';
import {
  attachedConnectors,
  type PlacedShape,
  placedShapes,
  type SceneOverrides,
  worldBounds,
} from './scene';
import { canLabel } from './shapes/label';
import { isShape } from './shapes/registry';

/** How much of the view's size is kept ready past each of its sides. */
const WINDOW_MARGIN = 0.5;
/** A window this many times wider than its view, after zooming in, is let go. */
const LOOSEST_WINDOW = 4;
/** Text lower than this on screen, in pixels, cannot be read. */
export const LEGIBLE_TEXT = 4;

export type ViewSize = Readonly<{ width: number; height: number }>;

/** The part of the scene the camera shows. */
export function viewBounds(camera: Camera, size: ViewSize): Bounds {
  return {
    ...screenToWorld(camera, { x: 0, y: 0 }),
    width: size.width / camera.scale,
    height: size.height / camera.scale,
  };
}

export const overlaps = (a: Bounds, b: Bounds, margin = 0) =>
  a.x - margin <= b.x + b.width &&
  a.y - margin <= b.y + b.height &&
  a.x + a.width + margin >= b.x &&
  a.y + a.height + margin >= b.y;

const contains = (outer: Bounds, inner: Bounds) =>
  outer.x <= inner.x &&
  outer.y <= inner.y &&
  outer.x + outer.width >= inner.x + inner.width &&
  outer.y + outer.height >= inner.y + inner.height;

/**
 * The part of the scene to keep drawn for a view. It reaches past the view and
 * stays the same until the view leaves it, so most pans and zooms change
 * nothing but the camera.
 */
export function drawnWindow(view: Bounds, previous?: Bounds): Bounds {
  if (
    previous &&
    contains(previous, view) &&
    previous.width <= view.width * LOOSEST_WINDOW
  )
    return previous;
  const x = view.width * WINDOW_MARGIN,
    y = view.height * WINDOW_MARGIN;
  return {
    x: view.x - x,
    y: view.y - y,
    width: view.width + x * 2,
    height: view.height + y * 2,
  };
}

/** The shapes a gesture draws elsewhere: those inside what it transforms, and
 * the connectors bound to them. */
export function transformedShapes(
  doc: GraphicsDocument,
  ids: readonly string[]
): ReadonlySet<string> {
  const shapes = new Set<string>();
  const attached = attachedConnectors(doc);
  const visit = (id: string) => {
    if (!isShape(doc.items[id])) {
      children(doc, id).forEach(visit);
      return;
    }
    shapes.add(id);
    for (const connector of attached.get(id) ?? []) shapes.add(connector);
  };
  ids.forEach(visit);
  return shapes;
}

/** The size of a shape's text at a scale of 1, if it has any. */
function textSize({ item, worldTransform }: PlacedShape): number | undefined {
  const text = item.type === 'text' ? item.geometry : undefined;
  const label = canLabel(item) ? item.geometry.label : undefined;
  const fontSize = (text ?? label)?.fontSize;
  return fontSize === undefined
    ? undefined
    : fontSize * Math.hypot(worldTransform[0], worldTransform[1]);
}

/**
 * The shapes to draw inside `window`, and for each whether its text can be read
 * at `scale`.
 */
export function shapesToDraw(
  doc: GraphicsDocument,
  window: Bounds,
  scale: number,
  gesture: {
    overrides: SceneOverrides;
    transformed: ReadonlySet<string>;
  }
): ReadonlyMap<string, boolean> {
  const shapes = new Map<string, boolean>();
  for (const shape of placedShapes(doc)) {
    const { id, padding } = shape;
    const visible =
      overlaps(shape.bounds, window, padding) ||
      (gesture.transformed.has(id) &&
        overlaps(worldBounds(doc, id, gesture.overrides), window, padding));
    if (!visible) continue;
    const size = textSize(shape);
    shapes.set(id, size === undefined || size * scale >= LEGIBLE_TEXT);
  }
  return shapes;
}
