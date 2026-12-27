import { createRoot, createSignal } from 'solid-js';
import { afterEach, describe, expect, it } from 'vitest';
import type { BlockViewRow } from '../component/block-views';
import {
  type BoardChange,
  type BoardElement,
  type BoardSection,
  MAX_BOARD_ELEMENTS,
  stackBoxes,
} from '../component/board-elements';
import { createBoardEditor } from './create-board-editor';

function row(key: string): BlockViewRow {
  return {
    key,
    id: key,
    depth: 0,
    text: key,
    heading: false,
    hasChildren: false,
    tags: [],
    fields: {},
    fieldTypes: {},
  };
}

function section(id: string, size: number, x = 0): BoardSection {
  return {
    kind: 'section',
    id,
    x,
    y: 0,
    width: size,
    height: size,
    title: '',
    color: 'blue',
  };
}

describe('createBoardEditor', () => {
  let dispose: (() => void) | undefined;
  afterEach(() => dispose?.());

  function setup(initial: BoardElement[] = []) {
    const [elements, setElements] = createSignal(initial);
    const changes: BoardChange[] = [];
    const placed = new Map([
      ['a', { x: 16, y: 16 }],
      ['b', { x: 2000, y: 16 }],
    ]);
    const editor = createRoot((stop) => {
      dispose = stop;
      return createBoardEditor({
        host: () => ({
          elements,
          change: (change) => {
            changes.push(change);
            const edited = new Set(
              change.elements.map((edit) => (edit.before ?? edit.value)?.id)
            );
            setElements((current) => [
              ...current.filter((item) => !edited.has(item.id)),
              ...change.elements.flatMap(({ value }) => value ?? []),
            ]);
            return true;
          },
          open: () => {},
          files: {
            upload: async () => undefined,
            imageUrl: async () => '',
            DocumentName: () => null,
            Picker: () => null,
          },
        }),
        rows: () => [row('a'), row('b')],
        placed: () => placed,
        editable: () => true,
        center: () => ({ x: 300, y: 200 }),
      });
    });
    return { editor, elements, changes };
  }

  it('pins only the cards a new section takes in', () => {
    const { editor, elements, changes } = setup();
    editor.add({
      kind: 'section',
      title: '',
      color: 'blue',
      width: 560,
      height: 400,
    });
    expect(elements()).toMatchObject([{ kind: 'section', x: 20, y: 0 }]);
    expect(changes[0].cards?.map((card) => card.row.id)).toEqual(['a']);
  });

  it('centers an element on the given point instead of the view', () => {
    const { editor, elements } = setup();
    editor.add(
      {
        kind: 'board',
        documentId: 'd',
        fileType: 'md',
        width: 100,
        height: 100,
      },
      { x: 1000, y: 900 }
    );
    expect(elements()).toMatchObject([{ x: 950, y: 850 }]);
  });

  it('draws an arrow between two different ends', () => {
    const { editor, elements } = setup();
    editor.toggleConnecting();
    editor.connect({ type: 'block', id: 'a' });
    editor.connect({ type: 'block', id: 'a' });
    expect(elements()).toEqual([]);
    editor.connect({ type: 'block', id: 'b' });
    expect(elements()).toMatchObject([
      { kind: 'arrow', from: { id: 'a' }, to: { id: 'b' }, label: '' },
    ]);
    expect(editor.connecting()).toBeUndefined();
  });

  it('keeps the order of elements while one outgrows another', () => {
    const { editor } = setup([section('s1', 200), section('s2', 300, 400)]);
    const before = editor.elements().map((item) => item.id);
    const [target] = editor.elements();
    if (target.kind === 'arrow') throw new Error('Not a section');
    editor.start('resize', target);
    editor.drag({ x: 400, y: 400 });
    const now = editor.elements();
    expect(now).toMatchObject([{ width: 600 }, { width: 300 }]);
    expect(now.map((item) => item.id)).toEqual(before);
    expect(
      stackBoxes(
        now.flatMap((item) => (item.kind === 'arrow' ? [] : item))
      ).map((item) => item.id)
    ).toEqual(['s1', 's2']);
  });

  it('is full at the most elements a board can hold', () => {
    const many = Array.from({ length: MAX_BOARD_ELEMENTS }, (_, index) =>
      section(`s${index}`, 64)
    );
    expect(setup(many.slice(1)).editor.full()).toBe(false);
    expect(setup(many).editor.full()).toBe(true);
  });
});
