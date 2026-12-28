import {
  type Accessor,
  batch,
  createMemo,
  createRenderEffect,
  createSignal,
  on,
  onCleanup,
  untrack,
} from 'solid-js';
import type {
  Bounds,
  Camera,
  GraphicsDocument,
  ShapeKind,
} from '../core/model';
import { drawableIds, placedShapes, type SceneOverrides } from '../core/scene';
import {
  drawnWindow,
  overlaps,
  shapesToDraw,
  transformedShapes,
  type ViewSize,
  viewBounds,
} from '../core/visible-scene';

/** Smaller scenes are drawn whole, as they always were. */
const LARGE_SCENE = 300;
/** Time one frame may spend on drawing shapes that came into reach. */
const FRAME_BUDGET_MS = 8;
/** The same while a board opens and there is nothing yet to keep moving. */
const OPENING_BUDGET_MS = 24;
/** Shapes handled between two looks at the clock. */
const CHUNK = 16;
/** Text appears and goes at steps of a quarter of a doubling of the scale. */
const SCALE_STEPS = 4;

/** Items that hold state of their own (a playing video, an open document)
 * stay once they were drawn. */
const KEPT_KINDS: ReadonlySet<ShapeKind> = new Set([
  'image',
  'video',
  'document',
  'artifact',
]);
const NO_SHAPES: ReadonlySet<string> = new Set();

type Change = Readonly<{ id: string; drawn: boolean; text: boolean }>;

/**
 * Which shapes of a large scene are in the page. Those near the view are drawn,
 * the ones in the view first and a few per frame, so neither opening a board
 * nor moving over it waits for all of it.
 */
export function createSceneMounts(options: {
  enabled: Accessor<boolean>;
  scene: Accessor<GraphicsDocument>;
  overrides: Accessor<SceneOverrides>;
  camera: Accessor<Camera>;
  size: Accessor<ViewSize | undefined>;
}) {
  const { scene, camera } = options;
  const partial = createMemo(
    () => options.enabled() && drawableIds(scene()).length > LARGE_SCENE
  );
  const transformedIds = createMemo(
    () => Object.keys(options.overrides()),
    undefined,
    {
      equals: (a, b) =>
        a.length === b.length && a.every((id, i) => id === b[i]),
    }
  );
  const transformed = createMemo(() => {
    const ids = transformedIds();
    return ids.length ? transformedShapes(scene(), ids) : NO_SHAPES;
  });

  const window = createMemo<Bounds | undefined>((previous) => {
    const size = options.size();
    if (!partial() || !size) return undefined;
    return drawnWindow(viewBounds(camera(), size), previous);
  });
  const textScale = createMemo(
    () =>
      2 ** (Math.floor(Math.log2(camera().scale) * SCALE_STEPS) / SCALE_STEPS)
  );
  const wanted = createMemo(() => {
    const bounds = window();
    if (!bounds) return undefined;
    return shapesToDraw(scene(), bounds, textScale(), {
      overrides: transformed().size ? options.overrides() : {},
      transformed: transformed(),
    });
  });

  /** The shapes of a large scene in the page, and whether their text is. */
  const drawn = new Map<string, boolean>();
  const [drawnChanged, setDrawnChanged] = createSignal(undefined, {
    equals: false,
  });
  const [pending, setPending] = createSignal(false);
  const rows = new Map<string, (text: boolean) => void>();

  /** What is left to do, the most visible first. */
  const changes = (): Change[] => {
    const target = wanted();
    const size = options.size();
    if (!target || !size) return [];
    const view = viewBounds(camera(), size);
    const inView: Change[] = [],
      nearby: Change[] = [],
      gone: Change[] = [];
    for (const { id, bounds, padding } of placedShapes(scene())) {
      const text = target.get(id);
      if (text === undefined || drawn.get(id) === text) continue;
      const change = { id, drawn: true, text };
      if (overlaps(bounds, view, padding)) inView.push(change);
      else nearby.push(change);
    }
    for (const id of drawn.keys()) {
      if (target.has(id)) continue;
      const item = scene().items[id];
      const kept =
        item && item.type !== 'group' && item.type !== 'surface'
          ? KEPT_KINDS.has(item.type)
          : false;
      if (!kept) gone.push({ id, drawn: false, text: false });
    }
    return [...inView, ...gone, ...nearby];
  };

  const apply = (some: readonly Change[]) =>
    batch(() => {
      let mounted = false;
      for (const { id, drawn: draw, text } of some) {
        mounted ||= drawn.has(id) !== draw;
        if (draw) drawn.set(id, text);
        else drawn.delete(id);
        rows.get(id)?.(text);
      }
      if (mounted) setDrawnChanged();
    });

  let left: Change[] = [];
  let budget = OPENING_BUDGET_MS;
  let frame: number | undefined;
  let disposed = false;
  const drawSome = () => {
    if (disposed) return;
    const deadline = performance.now() + budget;
    let next = 0;
    while (next < left.length && performance.now() < deadline) {
      apply(left.slice(next, next + CHUNK));
      next += CHUNK;
    }
    left = left.slice(next);
    if (left.length && frame === undefined)
      frame = requestAnimationFrame(() => {
        frame = undefined;
        drawSome();
      });
    if (drawn.size && !left.length) budget = FRAME_BUDGET_MS;
    setPending(left.length > 0);
  };
  let planned = false;
  createRenderEffect(
    on(wanted, () => {
      if (planned) return;
      planned = true;
      setPending(true);
      // After the change that asked for it and before the next paint: a shape
      // drawn by hand must not blink, and the clock has to see the real cost.
      queueMicrotask(() => {
        planned = false;
        if (disposed) return;
        left = untrack(changes);
        drawSome();
      });
    })
  );
  onCleanup(() => {
    disposed = true;
    if (frame !== undefined) cancelAnimationFrame(frame);
  });

  let wasPartial = false;
  const ids = createMemo<readonly string[]>((previous) => {
    const all = drawableIds(scene());
    drawnChanged();
    if (!partial()) {
      wasPartial = false;
      return all;
    }
    if (!wasPartial) {
      // A scene that has just grown large starts from everything it had drawn.
      wasPartial = true;
      drawn.clear();
      for (const id of previous) drawn.set(id, true);
    }
    return all.filter((id) => drawn.has(id));
  }, []);
  createRenderEffect(
    on(partial, (large) => {
      if (!large)
        batch(() => {
          for (const setText of rows.values()) setText(true);
        });
    })
  );
  return {
    ids,
    /** Whether shapes within reach are still being drawn. */
    pending: createMemo(() => partial() && (pending() || !window())),
    /** The shapes the gesture in hand draws elsewhere. */
    transformed,
    /** For one drawn shape: whether its text can be read. */
    createTextVisible(id: string): Accessor<boolean> {
      const [text, setText] = createSignal(drawn.get(id) ?? true);
      rows.set(id, setText);
      onCleanup(() => {
        if (rows.get(id) === setText) rows.delete(id);
      });
      return () => !partial() || text();
    },
  };
}
