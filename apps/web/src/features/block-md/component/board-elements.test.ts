import { $receiveWorkspace } from '@core/component/LexicalMarkdown/collaboration/workspace-state';
import {
  $setId,
  type NodeIdMappings,
  nodeIdPlugin,
} from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
  type LexicalEditor,
  ParagraphNode,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import { $projectRow, editBlockData } from './block-data';
import { $readBlockOutline } from './block-outline';
import { type BlockViewRow, placeBlockCards } from './block-views';
import {
  type $changeBoardElements,
  $readBoardElements,
  arrowLine,
  type BoardArrow,
  type BoardElement,
  type BoardSection,
  MAX_BOARD_ELEMENTS,
  moveElement,
  removeElement,
  resizeElement,
  sectionContents,
} from './board-elements';

const SECTION: BoardSection = {
  kind: 'section',
  id: 's1',
  x: 0,
  y: 0,
  width: 600,
  height: 400,
  title: 'Идеи',
  color: 'green',
};
const IMAGE: BoardElement = {
  kind: 'image',
  id: 'i1',
  x: 40,
  y: 60,
  width: 200,
  height: 100,
  source: 'sfs',
  file: 'file-1',
  alt: 'chart.png',
};
const NESTED: BoardElement = {
  kind: 'board',
  id: 'b1',
  x: 900,
  y: 60,
  width: 240,
  height: 144,
  documentId: 'doc-2',
  fileType: 'canvas',
};
const ARROW: BoardArrow = {
  kind: 'arrow',
  id: 'a1',
  from: { type: 'element', id: 's1' },
  to: { type: 'element', id: 'b1' },
  label: 'ведёт к',
};
const ALL = [SECTION, IMAGE, NESTED, ARROW];

function setup() {
  const editor = createEditor({
    nodes: [ParagraphNode],
    onError: (error) => {
      throw error;
    },
  });
  const mappings: NodeIdMappings = {
    idToNodeKeyMap: new Map(),
    nodeKeyToIdMap: new Map(),
  };
  nodeIdPlugin({ nodes: [ParagraphNode], mappings })(editor);
  editor.setRootElement(document.createElement('div'));
  editor.update(
    () => {
      for (const name of ['one', 'two', 'three']) {
        const node = $createParagraphNode().append($createTextNode(name));
        $getRoot().append(node);
        $setId(node, name);
      }
    },
    { discrete: true }
  );
  return editor;
}

function elements(editor: LexicalEditor) {
  return editor
    .getEditorState()
    .read($readBoardElements)
    .toSorted((a, b) => a.id.localeCompare(b.id));
}
function rows(editor: LexicalEditor): BlockViewRow[] {
  return editor
    .getEditorState()
    .read(() => $readBlockOutline().map($projectRow));
}
function change(
  editor: LexicalEditor,
  changes: Parameters<typeof $changeBoardElements>[0]
) {
  return editBlockData(editor, () => true, {
    kind: 'board',
    elements: changes,
  });
}
const byId = (items: readonly BoardElement[]) =>
  items.toSorted((a, b) => a.id.localeCompare(b.id));

describe('stored board elements', () => {
  it('keeps a section, arrow, image and nested board after a reload', () => {
    const editor = setup();
    expect(
      change(
        editor,
        ALL.map((value) => ({ value }))
      )
    ).toBe(true);
    const saved = JSON.stringify(editor.getEditorState().toJSON());
    const reopened = setup();
    reopened.setEditorState(reopened.parseEditorState(saved));
    expect(elements(reopened)).toEqual(byId(ALL));
  });

  it('keeps both changes when two people edit different elements', () => {
    const base = setup();
    change(
      base,
      ALL.map((value) => ({ value }))
    );
    const state = JSON.stringify(base.getEditorState().toJSON());
    const peer = setup();
    peer.setEditorState(peer.parseEditorState(state));
    const renamed = { ...SECTION, title: 'Планы' };
    change(peer, [{ before: SECTION, value: renamed }]);
    const key = Object.keys(peer.getEditorState().toJSON().root.$ ?? {}).filter(
      (name) => name.includes('s1')
    );
    expect(key).toHaveLength(1);

    const captioned = { ...ARROW, label: 'затем' };
    change(base, [{ before: ARROW, value: captioned }]);
    base.update(
      () => {
        const mine = $getRoot().exportJSON().$ ?? {};
        const theirs = peer.getEditorState().toJSON().root.$ ?? {};
        $receiveWorkspace({ ...mine, [key[0]]: theirs[key[0]] });
      },
      { discrete: true }
    );
    expect(elements(base)).toEqual(byId([renamed, IMAGE, NESTED, captioned]));
  });

  it('saves nothing when any part of a change is stale or invalid', () => {
    const editor = setup();
    change(editor, [{ value: SECTION }]);
    const stale = { ...SECTION, title: 'Old' };
    expect(
      change(editor, [
        { value: IMAGE },
        { before: stale, value: { ...stale, x: 10 } },
      ])
    ).toBe(false);
    expect(change(editor, [{ value: { ...IMAGE, width: 1 } }])).toBe(false);
    expect(elements(editor)).toEqual([SECTION]);

    const [first] = rows(editor);
    expect(
      editBlockData(editor, () => true, {
        kind: 'board',
        elements: [{ value: IMAGE }],
        cards: [
          {
            row: { ...first, position: { x: 5, y: 5 } },
            value: { x: 1, y: 1 },
          },
        ],
      })
    ).toBe(false);
    expect(elements(editor)).toEqual([SECTION]);
  });

  it('stops adding at the limit but still allows edits and removals', () => {
    const editor = setup();
    const many = Array.from({ length: MAX_BOARD_ELEMENTS }, (_, index) => ({
      ...SECTION,
      id: `s${index}`,
    }));
    expect(
      change(
        editor,
        many.map((value) => ({ value }))
      )
    ).toBe(true);
    expect(change(editor, [{ value: IMAGE }])).toBe(false);
    expect(
      change(editor, [{ before: many[0], value: { ...many[0], title: 'x' } }])
    ).toBe(true);
    expect(change(editor, [{ before: many[1] }])).toBe(true);
    expect(change(editor, [{ value: IMAGE }])).toBe(true);
  });

  it('shows the readable elements beside one a newer version saved', () => {
    const editor = setup();
    change(editor, [{ value: SECTION }]);
    editor.update(
      () => {
        const bag = $getRoot().exportJSON().$ ?? {};
        $receiveWorkspace({
          ...bag,
          [`blockBoard-${encodeURIComponent('"x"')}`]: JSON.stringify([
            0,
            { kind: 'sticker', id: 'x' },
          ]),
        });
      },
      { discrete: true }
    );
    expect(elements(editor)).toEqual([SECTION]);
  });

  it('removes the arrows that end on a removed element', () => {
    const editor = setup();
    change(
      editor,
      ALL.map((value) => ({ value }))
    );
    expect(editBlockData(editor, () => true, removeElement(ALL, NESTED))).toBe(
      true
    );
    expect(elements(editor)).toEqual(byId([SECTION, IMAGE]));
  });
});

describe('sections', () => {
  it('move the cards and elements inside them, and nothing else', () => {
    const editor = setup();
    change(
      editor,
      ALL.map((value) => ({ value }))
    );
    const all = rows(editor);
    const { positions } = placeBlockCards(all);
    const contents = sectionContents(SECTION, all, positions, ALL);
    // The first two cards sit at x 24 and 288; the third starts at 552.
    expect(contents.rows.map((row) => row.id)).toEqual(['one', 'two']);
    expect(contents.elements).toEqual([IMAGE]);
    expect(
      editBlockData(
        editor,
        () => true,
        moveElement(SECTION, contents, positions, { x: 100, y: 50 })
      )
    ).toBe(true);
    expect(elements(editor)).toEqual(
      byId([
        { ...SECTION, x: 100, y: 50 },
        { ...IMAGE, x: 140, y: 110 },
        NESTED,
        ARROW,
      ])
    );
    expect(rows(editor).map((row) => row.position)).toEqual([
      { x: 124, y: 74 },
      { x: 388, y: 74 },
      undefined,
    ]);
  });

  it('keep their layout when dragged past the edge of the board', () => {
    const section = { ...SECTION, x: 30, y: 30 };
    const image = { ...IMAGE, x: 80, y: 90 };
    const moved = moveElement(
      section,
      { rows: [], elements: [image] },
      new Map(),
      { x: -500, y: -500 }
    );
    expect(moved.elements.map(({ value }) => value)).toEqual([
      { ...section, x: 0, y: 0 },
      { ...image, x: 50, y: 60 },
    ]);
  });
});

describe('geometry', () => {
  it('keeps an image in proportion when it is resized', () => {
    expect(
      resizeElement(IMAGE as typeof IMAGE & { kind: 'image' }, 200, 0)
    ).toEqual({ ...IMAGE, width: 400, height: 200 });
  });

  it('runs an arrow between the facing edges with its caption in the middle', () => {
    const box = { y: 0, width: 100, height: 100 };
    const line = arrowLine({ ...box, x: 0 }, { ...box, x: 300 });
    expect(line.path).toMatch(/^M100 50L300 50/);
    expect(line.label).toEqual({ x: 200, y: 50 });
    expect(arrowLine({ ...box, x: 0 }, { ...box, x: 50 }).path).toBe('');
  });
});
