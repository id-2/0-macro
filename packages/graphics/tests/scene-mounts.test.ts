import { createRoot, createSignal } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import {
  type Camera,
  createScene,
  type ShapeItem,
  translation,
} from '../src/core';
import { createSceneMounts } from '../src/solid/create-scene-mounts';

/** The largest scene that is drawn whole. */
const WHOLE = 300;
const HOME: Camera = { x: 0, y: 0, scale: 1 };
const FAR = 100_000;

const disposers: (() => void)[] = [];
beforeEach(() => {
  vi.useFakeTimers({
    toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance'],
  });
});
afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

/** Texts within one view, but for those moved to `x`. */
const board = (count: number, moved: Readonly<Record<number, number>> = {}) =>
  createScene(
    Array.from(
      { length: count },
      (_, index): ShapeItem<'text'> => ({
        id: `text-${index}`,
        type: 'text',
        placement: {
          parentId: 'scene-root',
          sortKey: `a${String(index).padStart(4, '0')}V`,
        },
        transform: translation(
          moved[index] ?? (index % 20) * 40,
          Math.floor(index / 20) * 30
        ),
        geometry: {
          width: 30,
          height: 20,
          content: 'Text',
          fontSize: 16,
          fontFamily: 'sans',
          autoWidth: false,
        },
        appearance: { fill: 'black', stroke: 'transparent' },
      })
    )
  );

function mount(document: ReturnType<typeof board>, start = HOME) {
  return createRoot((dispose) => {
    disposers.push(dispose);
    const [scene, setScene] = createSignal(document);
    const [camera, setCamera] = createSignal(start);
    const mounts = createSceneMounts({
      enabled: () => true,
      scene,
      overrides: () => ({}),
      camera,
      size: () => ({ width: 1000, height: 800 }),
    });
    const settled = async () => {
      await Promise.resolve();
      vi.advanceTimersToNextFrame();
      expect(mounts.pending()).toBe(false);
      return mounts.ids().length;
    };
    return { mounts, setScene, setCamera, settled };
  });
}

it('draws only what is near the view of a large scene, and the rest once it is reached', async () => {
  const { settled, setCamera } = mount(board(WHOLE + 2, { 0: FAR, 1: FAR }));
  expect(await settled()).toBe(WHOLE);
  setCamera({ ...HOME, x: -FAR });
  expect(await settled()).toBe(2);
});

it('draws the shape that makes a scene large', async () => {
  const { settled, setScene } = mount(board(WHOLE));
  expect(await settled()).toBe(WHOLE);
  setScene(board(WHOLE + 1));
  expect(await settled()).toBe(WHOLE + 1);
});

it('keeps the scene drawn after one far away made it large', async () => {
  const { settled, setScene } = mount(board(WHOLE));
  setScene(board(WHOLE + 1, { [WHOLE]: FAR }));
  expect(await settled()).toBe(WHOLE);
  setScene(board(WHOLE + 1, { [WHOLE]: FAR, 0: 10 }));
  expect(await settled()).toBe(WHOLE);
});

it('shows text again after the scene was small in between', async () => {
  const { mounts, settled, setScene, setCamera } = mount(board(WHOLE + 1), {
    ...HOME,
    scale: 0.1,
  });
  await settled();
  const visible = createRoot((dispose) => {
    disposers.push(dispose);
    return mounts.createTextVisible('text-0');
  });
  expect(visible()).toBe(false);
  setScene(board(WHOLE));
  setCamera(HOME);
  await settled();
  setScene(board(WHOLE + 1));
  await settled();
  expect(visible()).toBe(true);
});

it('shows text of a shape that came back while the scene was small', async () => {
  const { mounts, settled, setScene, setCamera } = mount(board(WHOLE + 1), {
    ...HOME,
    scale: 0.1,
  });
  await settled();
  setScene(board(WHOLE));
  setCamera(HOME);
  await settled();
  const visible = createRoot((dispose) => {
    disposers.push(dispose);
    return mounts.createTextVisible('text-0');
  });
  setScene(board(WHOLE + 1));
  await settled();
  expect(visible()).toBe(true);
});

it('spreads the drawing of a large scene over frames and finishes it', async () => {
  let now = 0;
  vi.spyOn(performance, 'now').mockImplementation(() => (now += 8));
  const { mounts } = mount(board(WHOLE + 1));
  await Promise.resolve();
  const drawn = [mounts.ids().length];
  while (mounts.pending() && drawn.length < WHOLE) {
    vi.advanceTimersToNextFrame();
    drawn.push(mounts.ids().length);
  }
  expect(drawn.length).toBeGreaterThan(2);
  expect(drawn).toEqual([...drawn].sort((left, right) => left - right));
  expect(drawn.at(-1)).toBe(WHOLE + 1);
});
