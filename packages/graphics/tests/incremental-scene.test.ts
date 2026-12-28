import { LoroDoc } from 'loro-crdt';
import { afterEach, expect, it, vi } from 'vitest';
import {
  createScene,
  type GraphicsDocument,
  type GraphicsEditor,
  IDENTITY,
  translation,
} from '../src/core';
import { attachedConnectors, placedShapes } from '../src/core/scene';
import { createLoroSeed, readLoroGraphicsDocument } from '../src/loro';
import { createGraphicsPeerLab } from './helpers/peer-lab';

const COLUMNS = 6;
const SHAPES = 24;
const STEPS = 60;

const id = (index: number) => `box-${index}`;
const line = (index: number) => `line-${index}`;
const end = (index: number) => ({
  point: { x: 0, y: 0 },
  binding: { targetId: id(index), anchor: 'center' as const },
});

/** Boxes on a grid, a connector between every two neighbours, and two groups. */
function grid(): GraphicsDocument {
  const key = (index: number) => `a${String(index).padStart(3, '0')}V`;
  return createScene([
    ...[0, 1].map((group) => ({
      id: `group-${group}`,
      type: 'group' as const,
      placement: { parentId: 'scene-root', sortKey: key(group) },
      transform: translation(group * 40, 30),
    })),
    ...Array.from({ length: SHAPES }, (_, index) => ({
      id: id(index),
      type: 'rectangle' as const,
      placement: {
        parentId: index < 4 ? `group-${index % 2}` : 'scene-root',
        sortKey: key(index + 2),
      },
      transform: translation(
        (index % COLUMNS) * 200,
        Math.floor(index / COLUMNS) * 150
      ),
      geometry: { width: 100, height: 80 },
      appearance: { fill: 'red', stroke: 'black' },
    })),
    ...Array.from({ length: SHAPES - 1 }, (_, index) => ({
      id: line(index),
      type: 'connector' as const,
      placement: {
        parentId: 'scene-root',
        sortKey: key(index + SHAPES + 2),
      },
      transform: IDENTITY,
      appearance: { fill: 'transparent', stroke: 'black' },
      geometry: {
        start: end(index),
        end: end(index + 1),
        route: 'straight' as const,
        startHead: 'none' as const,
        endHead: 'arrow' as const,
      },
    })),
  ]);
}

const disposers: (() => void)[] = [];
afterEach(() => {
  for (const dispose of disposers.splice(0)) dispose();
});

function peers(document: GraphicsDocument) {
  const lab = createGraphicsPeerLab(document);
  disposers.push(lab.dispose);
  lab.setConnected(false);
  return { lab, editors: lab.peers.map((peer) => peer.editor) };
}

function move(editor: GraphicsEditor, target: string, x: number, y: number) {
  editor.select(target);
  editor.beginTransform(target, { x: 0, y: 0 });
  editor.updateTransform({ x, y });
  editor.commitTransform();
}

/** mulberry32, so a failure can be run again. */
function random(seed: number) {
  let state = seed;
  return (below: number) => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) % below;
  };
}

/** The same document with nothing cached for any part of it. */
const uncached = (document: GraphicsDocument): GraphicsDocument =>
  structuredClone(document);

it.each([1, 2, 3, 21])(
  'keeps the same scene through edits, undo and merges as one read from scratch (seed %i)',
  (seed) => {
    const { lab, editors } = peers(grid());
    const updates: Uint8Array[] = [];
    for (const { backend } of lab.peers)
      backend.subscribeUpdates((bytes) => updates.push(bytes));
    const pick = random(seed);
    for (let step = 0; step < STEPS; step++) {
      const editor = editors[pick(editors.length)]!;
      const shapes = Object.values(editor.document.items).filter(
        (item) => item.type !== 'surface'
      );
      const { id: target, type, placement } = shapes[pick(shapes.length)]!;
      const siblings = shapes.filter(
        (shape) => shape.placement.parentId === placement.parentId
      );
      const actions = [
        () => editor.setSelectionAppearance({ fill: `#00000${step % 10}` }),
        () => {
          for (const sibling of siblings.slice(0, 3))
            if (sibling.id !== target) editor.toggleSelection(sibling.id);
          if (siblings.length > 1) editor.groupSelection(`made-${step}`);
        },
        () => type === 'group' && editor.ungroupSelection(),
        () => editor.deleteSelection(),
        () => editor.undo(),
        () => editor.redo(),
        () => lab.syncNow(),
        () => move(editor, target, pick(300) - 150, pick(300) - 150),
        () => move(editor, target, pick(300) - 150, pick(300) - 150),
      ];
      editor.select(target);
      actions[pick(actions.length)]!();
      for (const { document } of editors)
        expect(placedShapes(document)).toEqual(
          placedShapes(uncached(document))
        );
    }
    lab.syncNow();
    const [left, right] = editors;
    expect(left!.document).toEqual(right!.document);

    // A replica that only ever saw the whole history at once.
    const doc = new LoroDoc();
    doc.import(createLoroSeed(grid()));
    doc.importBatch(updates);
    expect(left!.document).toEqual(readLoroGraphicsDocument(doc, 'scene-root'));
  }
);

it('leaves the items an edit does not touch identical, on both sides', () => {
  const { lab, editors } = peers(grid());
  const before = editors.map((editor) => editor.document);
  move(editors[0]!, id(8), 25, 0);
  lab.syncNow();
  editors.forEach((editor, side) => {
    const changed = Object.values(editor.document.items).filter(
      (item) => item.type !== 'surface' && item !== before[side]!.items[item.id]
    );
    expect(changed.map((item) => item.id)).toEqual([id(8)]);
  });
});

it('follows a bound connector when only the shape it joins moves', () => {
  const { editors } = peers(grid());
  const editor = editors[0]!;
  const place = () =>
    placedShapes(editor.document).find((shape) => shape.id === line(8))!.bounds;
  expect(attachedConnectors(editor.document).get(id(9))).toEqual([
    line(8),
    line(9),
  ]);
  const before = place();
  move(editor, id(9), 500, 0);
  expect(place().width).toBeGreaterThan(before.width);
  expect(placedShapes(editor.document)).toEqual(
    placedShapes(uncached(editor.document))
  );
});

it('tells session listeners nothing when only the camera moves', () => {
  const { editors } = peers(grid());
  const editor = editors[0]!;
  const session = vi.fn();
  editor.subscribeSession(session);
  editor.panBy({ x: 10, y: 0 });
  expect(session).not.toHaveBeenCalled();

  editor.select(id(8));
  editor.beginTransform(id(8), { x: 0, y: 0 });
  editor.updateTransform({ x: 30, y: 0 });
  editor.panBy({ x: 10, y: 0 });
  expect(editor.getSession().transform).toBeUndefined();
});

it('reads a scene again once the document changed, committed or not', () => {
  const doc = new LoroDoc();
  const node = doc.getTree('scene').createNode();
  node.data.set('id', 'box');
  node.data.set('kind', 'rectangle');
  node.data.set('pose', {
    parentId: 'root',
    transform: translation(0, 0),
    world: translation(0, 0),
    geometry: { width: 10, height: 10 },
  });
  node.data.set('textContent', null);
  node.data.set('labelStyle', null);
  node.data.set('fill', 'red');
  node.data.set('stroke', 'black');
  const first = readLoroGraphicsDocument(doc, 'root');
  expect(readLoroGraphicsDocument(doc, 'root')).toBe(first);

  node.data.set('fill', 'blue');
  expect(readLoroGraphicsDocument(doc, 'root').items.box).toMatchObject({
    appearance: { fill: 'blue' },
  });
  doc.commit();
  doc.getTree('scene').delete(node.id);
  expect(readLoroGraphicsDocument(doc, 'root').items.box).toBeUndefined();
});
