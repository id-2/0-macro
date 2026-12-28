import { expect, it } from 'vitest';
import {
  type Camera,
  createScene,
  type GraphicsDocument,
  IDENTITY,
  type ShapeItem,
  scaling,
  translation,
} from '../src/core';
import {
  drawnWindow,
  LEGIBLE_TEXT,
  shapesToDraw,
  transformedShapes,
  viewBounds,
} from '../src/core/visible-scene';

const VIEW = { width: 1000, height: 800 };
const STILL = { overrides: {}, transformed: new Set<string>() };

const box = (id: string, x: number, parentId = 'scene-root') =>
  ({
    id,
    type: 'rectangle',
    placement: { parentId, sortKey: `a${id}` },
    transform: translation(x, 0),
    geometry: { width: 100, height: 80 },
    appearance: { fill: 'red', stroke: 'black' },
  }) satisfies ShapeItem<'rectangle'>;

const connector = (from: string, to: string) =>
  ({
    id: `${from}-${to}`,
    type: 'connector',
    placement: { parentId: 'scene-root', sortKey: `az${from}` },
    transform: IDENTITY,
    appearance: { fill: 'transparent', stroke: 'black' },
    geometry: {
      start: {
        point: { x: 0, y: 0 },
        binding: { targetId: from, anchor: 'center' },
      },
      end: {
        point: { x: 0, y: 0 },
        binding: { targetId: to, anchor: 'center' },
      },
      route: 'straight',
      startHead: 'none',
      endHead: 'arrow',
    },
  }) satisfies ShapeItem<'connector'>;

const drawn = (doc: GraphicsDocument, camera: Camera) => [
  ...shapesToDraw(doc, viewBounds(camera, VIEW), camera.scale, STILL).keys(),
];

it('draws what the view shows, and a connector crossing it between two shapes outside', () => {
  const doc = createScene([
    box('b', -5000),
    box('c', 300),
    box('d', 5000),
    connector('b', 'd'),
    connector('d', 'd'),
  ]);
  expect(drawn(doc, { x: 0, y: 0, scale: 1 })).toEqual(['c', 'b-d']);
  // The camera's offset is in screen pixels.
  expect(drawn(doc, { x: -5000, y: 0, scale: 1 })).toEqual(['d', 'b-d', 'd-d']);
  expect(drawn(doc, { x: 500, y: 0, scale: 0.05 })).toHaveLength(5);
});

it('keeps its window through small pans and zooms and lets go of one far too wide', () => {
  const view = viewBounds({ x: 0, y: 0, scale: 1 }, VIEW);
  const first = drawnWindow(view);
  const panned = viewBounds({ x: -400, y: 100, scale: 1.2 }, VIEW);
  expect(drawnWindow(panned, first)).toBe(first);

  const left = viewBounds({ x: -600, y: 0, scale: 1 }, VIEW);
  const second = drawnWindow(left, first);
  expect(second).not.toBe(first);
  expect(second.x).toBeLessThan(left.x);

  const close = viewBounds({ x: 0, y: 0, scale: 3 }, VIEW);
  expect(drawnWindow(close, first).width).toBeLessThan(first.width);
});

it('draws a shape both where it is and where a gesture takes it', () => {
  const group = {
    id: 'g',
    type: 'group' as const,
    placement: { parentId: 'scene-root', sortKey: 'a0' },
    transform: translation(5000, 0),
  };
  const doc = createScene([group, box('b', 0, 'g'), box('c', 9000)]);
  const transformed = transformedShapes(doc, ['g']);
  expect([...transformed]).toEqual(['b']);
  const at = (x: number) =>
    shapesToDraw(doc, { x, y: 0, width: 1000, height: 800 }, 1, {
      overrides: { g: { ...group, transform: translation(100, 0) } },
      transformed,
    });
  expect([...at(0).keys()]).toEqual(['b']);
  expect([...at(4800).keys()]).toEqual(['b']);
  expect(at(2000).size).toBe(0);
});

it('redraws the connectors bound to a moved shape', () => {
  const doc = createScene([box('b', 0), box('c', 300), connector('b', 'c')]);
  expect([...transformedShapes(doc, ['c'])]).toEqual(['c', 'b-c']);
});

it('tells which text can be read from its size on screen', () => {
  const fontSize = 20;
  const text = {
    id: 't',
    type: 'text',
    placement: { parentId: 'scene-root', sortKey: 'a1' },
    transform: scaling(2),
    geometry: {
      width: 200,
      height: 40,
      content: 'Read me',
      fontSize,
      fontFamily: 'sans',
      autoWidth: false,
    },
    appearance: { fill: 'black', stroke: 'transparent' },
  } satisfies ShapeItem<'text'>;
  const doc = createScene([text, box('b', 0)]);
  const smallest = LEGIBLE_TEXT / (fontSize * 2);
  const window = { x: 0, y: 0, width: 1000, height: 800 };
  const read = (scale: number) => shapesToDraw(doc, window, scale, STILL);
  expect(read(smallest).get('t')).toBe(true);
  expect(read(smallest * 0.9).get('t')).toBe(false);
  // A shape without text has nothing to hide.
  expect(read(0.01).get('b')).toBe(true);
});
