import { $createCodeNode, CodeNode } from '@lexical/code';
import {
  $createListItemNode,
  $createListNode,
  ListItemNode,
  ListNode,
} from '@lexical/list';
import { $createHeadingNode, HeadingNode } from '@lexical/rich-text';
import {
  $createTableNodeWithDimensions,
  TableCellNode,
  TableNode,
  TableRowNode,
} from '@lexical/table';
import { $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  $isTextNode,
  createEditor,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import {
  $isOutlineTarget,
  $readBlockOutline,
  visibleOutlineBlocks,
} from './block-outline';
import {
  getVisibleHeadingIndexes,
  MARKDOWN_OUTLINE_INSET,
  MARKDOWN_OUTLINE_WIDTH,
  outlineFitsGutter,
  shouldShowOutline,
} from './MarkdownOutline';
import {
  $outlineLink,
  $outlineOptions,
  applyOutlineChange,
} from './outline-edit';

describe('getVisibleHeadingIndexes', () => {
  it('highlights every section overlapping the viewport', () => {
    expect(getVisibleHeadingIndexes([20, 100, 300, 700], 900, 80, 600)).toEqual(
      [0, 1, 2]
    );
  });

  it('keeps a long section highlighted after its heading scrolls away', () => {
    expect(getVisibleHeadingIndexes([-900, 700, 1000], 1300, 0, 600)).toEqual([
      0,
    ]);
  });

  it('does not select a heading below the viewport', () => {
    expect(getVisibleHeadingIndexes([700, 900, 1200], 1500, 0, 600)).toEqual(
      []
    );
  });

  it('excludes sections that only touch the viewport boundary', () => {
    expect(getVisibleHeadingIndexes([-100, 0, 300, 600], 900, 0, 600)).toEqual([
      1, 2,
    ]);
  });

  it('stops highlighting the last section after the editor ends', () => {
    expect(getVisibleHeadingIndexes([-600, -400, -200], 0, 0, 600)).toEqual([]);
  });

  it('includes the last section while its content is still visible', () => {
    expect(getVisibleHeadingIndexes([-600, -400, -200], 100, 0, 600)).toEqual([
      2,
    ]);
  });

  it('returns no selection without headings or a visible viewport', () => {
    expect(getVisibleHeadingIndexes([], 900, 0, 600)).toEqual([]);
    expect(getVisibleHeadingIndexes([0, 100, 200], 900, 300, 300)).toEqual([]);
  });
});

describe('shouldShowOutline', () => {
  it('requires layout eligibility and at least three headings', () => {
    expect(shouldShowOutline(2, true)).toBe(false);
    expect(shouldShowOutline(3, false)).toBe(false);
    expect(shouldShowOutline(3, true)).toBe(true);
  });
});

describe('outlineFitsGutter', () => {
  const fits = MARKDOWN_OUTLINE_INSET + MARKDOWN_OUTLINE_WIDTH;

  it('needs the whole rail to sit left of the text column', () => {
    expect(outlineFitsGutter(fits)).toBe(true);
    expect(outlineFitsGutter(fits - 1)).toBe(false);
  });

  it('rejects the gutters comment layouts leave for the text column', () => {
    // CommentLayoutMode.md and .xs pin the column to the container padding.
    expect(outlineFitsGutter(32)).toBe(false);
    expect(outlineFitsGutter(24)).toBe(false);
  });

  it('is unmeasured until the notebook has laid out', () => {
    expect(outlineFitsGutter(0)).toBe(false);
  });
});

describe('block outline', () => {
  it('keeps an inline parent label separate from its direct nested list', () => {
    const editor = createEditor({ nodes: [ListNode, ListItemNode] });
    editor.update(
      () => {
        const child = $createListItemNode().append($createTextNode('Nested'));
        const parent = $createListItemNode().append(
          $createTextNode('Parent'),
          $createListNode('bullet').append(child)
        );
        $getRoot().append($createListNode('bullet').append(parent));
      },
      { discrete: true }
    );
    const rows = editor.getEditorState().read($readBlockOutline);
    expect(rows.map(({ text, depth }) => [text, depth])).toEqual([
      ['Parent', 0],
      ['Nested', 1],
    ]);
    expect(rows[0].hasChildren).toBe(true);
  });

  it('keeps real list items under their heading and treats code and tables as single blocks', () => {
    const editor = createEditor({
      nodes: [
        ListNode,
        ListItemNode,
        HeadingNode,
        CodeNode,
        TableNode,
        TableRowNode,
        TableCellNode,
      ],
      onError: (error) => {
        throw error;
      },
    });
    editor.update(
      () => {
        const list = $createListNode('bullet');
        const a = $createListItemNode().append($createTextNode('Parent'));
        const b = $createListItemNode().append($createTextNode('Child'));
        const c = $createListItemNode().append($createTextNode('Leaf'));
        const peer = $createListItemNode().append($createTextNode('Sibling'));
        list.append(a, b, c, peer);
        $getRoot().append(
          $createHeadingNode('h1').append($createTextNode('Repeated')),
          $createParagraphNode().append($createTextNode('Introduction')),
          $createHeadingNode('h3').append($createTextNode('Details')),
          list,
          $createHeadingNode('h1').append($createTextNode('Repeated')),
          $createCodeNode().append($createTextNode('one\ntwo')),
          $createTableNodeWithDimensions(2, 2)
        );
        b.setIndent(1);
        c.setIndent(2);
      },
      { discrete: true }
    );

    const before = editor.getEditorState();
    const rows = before.read($readBlockOutline);
    expect(rows.map((r) => r.depth)).toEqual([0, 1, 1, 2, 3, 4, 2, 0, 1, 1]);
    expect(rows.filter((r) => r.hasChildren).map((r) => r.text)).toEqual([
      'Repeated',
      'Details',
      'Parent',
      'Child',
      'Repeated',
    ]);
    const folded = new Set([rows[0].key]);
    expect(visibleOutlineBlocks(rows, undefined, folded)).toEqual([
      rows[0],
      ...rows.slice(7),
    ]);
    expect(
      visibleOutlineBlocks(rows, rows[3].key, folded).map((r) => r.text)
    ).toEqual(['Parent', 'Child', 'Leaf']);
    expect(visibleOutlineBlocks(rows, rows[7].key, folded)).toEqual(
      rows.slice(7)
    );
    expect(editor.getEditorState()).toBe(before);
  });

  it('rejects removed and reassigned blocks despite identical text', () => {
    const editor = createEditor();
    editor.update(
      () => {
        const first = $createParagraphNode().append($createTextNode('Same'));
        const second = $createParagraphNode().append($createTextNode('Same'));
        $setId(first, 'first');
        $setId(second, 'second');
        $getRoot().append(first, second);
      },
      { discrete: true }
    );
    const original = editor.getEditorState().read($readBlockOutline);
    expect(
      editor.getEditorState().read(() => $isOutlineTarget(original[1]))
    ).toBe(true);

    editor.update(
      () => {
        const [first, second] = $getRoot().getChildren();
        first.remove();
        $setId(second, 'replacement');
      },
      { discrete: true }
    );
    editor.getEditorState().read(() => {
      expect($isOutlineTarget(original[0])).toBe(false);
      expect($isOutlineTarget(original[1])).toBe(false);
      expect($isOutlineTarget($readBlockOutline()[0])).toBe(true);
    });
  });
});

describe('editing from the outline', () => {
  it('edits the full run, not its clipped preview, and rejects stale or unauthorized edits', () => {
    const editor = createEditor();
    const original = 'word '.repeat(50);
    editor.update(
      () => {
        const node = $createParagraphNode().append(
          $createTextNode(original).toggleFormat('bold')
        );
        $setId(node, 'block');
        $getRoot().append(node);
      },
      { discrete: true }
    );
    const [row] = editor.getEditorState().read($readBlockOutline);
    const before = editor
      .getEditorState()
      .read(() => $outlineOptions(row)?.text);
    expect(before).toBe(original);
    const edit = {
      type: 'edit',
      row,
      before: original,
      text: 'Updated',
    } as const;
    expect(applyOutlineChange(editor, () => false, edit)).toBe(false);
    editor.setEditable(false);
    expect(applyOutlineChange(editor, () => true, edit)).toBe(false);
    editor.setEditable(true);
    expect(applyOutlineChange(editor, () => true, edit)).toBe(true);
    expect(
      applyOutlineChange(editor, () => true, { ...edit, text: 'Stale' })
    ).toBe(false);
    editor.getEditorState().read(() => {
      const leaf = $getRoot().getFirstDescendant();
      expect($isTextNode(leaf) && leaf.hasFormat('bold')).toBe(true);
      expect(leaf?.getTextContent()).toBe('Updated');
      expect($readBlockOutline()[0].id).toBe('block');
    });
  });

  it('does not replace multiple formatted spans with a plain string', () => {
    const editor = createEditor();
    editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append(
            $createTextNode('one'),
            $createTextNode('two').toggleFormat('italic')
          )
        );
      },
      { discrete: true }
    );
    const [row] = editor.getEditorState().read($readBlockOutline);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'edit',
        row,
        before: 'onetwo',
        text: 'changed',
      })
    ).toBe(false);
    expect(
      editor.getEditorState().read(() =>
        $getRoot()
          .getAllTextNodes()
          .map((n) => n.getTextContent())
      )
    ).toEqual(['one', 'two']);
  });

  it('moves a list item with its child, adds a sibling outside its branch and preserves durable IDs', () => {
    const editor = createEditor({ nodes: [ListNode, ListItemNode] });
    editor.update(
      () => {
        const list = $createListNode('bullet');
        const items = ['A', 'B', 'C', 'D'].map((label) => {
          const item = $createListItemNode().append($createTextNode(label));
          $setId(item, label);
          return item;
        });
        $getRoot().append(list.append(...items));
        items[2].setIndent(1);
      },
      { discrete: true }
    );
    const [, row] = editor.getEditorState().read($readBlockOutline);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row,
        direction: 'indent',
      })
    ).toBe(true);
    expect(
      editor
        .getEditorState()
        .read($readBlockOutline)
        .map((r) => [r.id, r.depth])
    ).toEqual([
      ['A', 0],
      ['B', 1],
      ['C', 2],
      ['D', 0],
    ]);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row,
        direction: 'outdent',
      })
    ).toBe(true);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row,
        direction: 'down',
      })
    ).toBe(true);
    expect(
      applyOutlineChange(editor, () => true, { type: 'insert', row, text: 'E' })
    ).toBe(true);
    expect(
      editor
        .getEditorState()
        .read($readBlockOutline)
        .map((r) => [r.text, r.depth])
    ).toEqual([
      ['A', 0],
      ['D', 0],
      ['B', 0],
      ['C', 1],
      ['E', 0],
    ]);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row,
        direction: 'up',
      })
    ).toBe(true);
    expect(
      editor
        .getEditorState()
        .read($readBlockOutline)
        .map((r) => [r.id, r.depth])
    ).toEqual([
      ['A', 0],
      ['B', 0],
      ['C', 1],
      ['D', 0],
      [null, 0],
    ]);
  });

  it('exchanges an entire section, preserving nested headings and paragraphs', () => {
    const editor = createEditor({ nodes: [HeadingNode] });
    editor.update(
      () => {
        $getRoot().append(
          $createHeadingNode('h1').append($createTextNode('First')),
          $createHeadingNode('h2').append($createTextNode('Child')),
          $createParagraphNode().append($createTextNode('Body')),
          $createHeadingNode('h1').append($createTextNode('Last')),
          $createParagraphNode().append($createTextNode('End'))
        );
      },
      { discrete: true }
    );
    const [first, child] = editor.getEditorState().read($readBlockOutline);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row: child,
        direction: 'up',
      })
    ).toBe(false);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row: first,
        direction: 'down',
      })
    ).toBe(true);
    expect(
      editor
        .getEditorState()
        .read($readBlockOutline)
        .map((r) => r.text)
    ).toEqual(['Last', 'End', 'First', 'Child', 'Body']);
  });

  it('rejects ambiguous or replaced block ids when copying a block link', () => {
    const editor = createEditor();
    editor.update(
      () => {
        const paragraph = $createParagraphNode().append(
          $createTextNode('Body')
        );
        $setId(paragraph, 'test-node');
        $getRoot().append(paragraph);
      },
      { discrete: true }
    );
    const [row] = editor.getEditorState().read($readBlockOutline);
    const link = () =>
      editor.getEditorState().read(() => $outlineLink(row, 'doc'));
    expect(link()).toContain('/app/md/doc?node_id=test-node');
    editor.update(
      () => {
        const second = $createParagraphNode().append($createTextNode('Second'));
        $setId(second, 'test-node');
        $getRoot().append(second);
      },
      { discrete: true }
    );
    expect(link()).toBeUndefined();
    editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
    });
    expect(link()).toBeUndefined();
  });
});

import {
  type BlockViewRow,
  defaultBlockViewConfig,
  offsetCard,
  placeBlockCards,
  projectBlocks,
} from './block-views';

describe('document block projections', () => {
  const seed: BlockViewRow = {
    id: 'alpha',
    key: 'a',
    text: 'First',
    tags: ['todo', 'priority'],
    depth: 0,
    heading: false,
    hasChildren: false,
    fields: { text: '2' },
  };
  const rows: BlockViewRow[] = [
    seed,
    {
      ...seed,
      key: 'b',
      id: 'beta',
      text: 'Second',
      tags: ['priority'],
      fields: { text: '10' },
    },
    {
      ...seed,
      key: 'c',
      id: 'gamma',
      text: 'Third',
      tags: ['priority'],
      fields: {},
    },
    { ...seed, key: 'd', id: 'delta', text: 'Fourth', tags: [], fields: {} },
  ];

  it('uses typed names independently of built-in columns and retains source order', () => {
    const view = projectBlocks(
      rows,
      {
        ...defaultBlockViewConfig(),
        tag: 'priority',
        group: 'tag',
        sort: 'field:text',
        descending: true,
      },
      'en'
    );
    expect(view.visible.map((r) => r.key)).toEqual(['b', 'a', 'c']);
    expect(view.groups.get('priority')?.map((r) => r.key)).toEqual(['b', 'c']);
    expect(view.groups.get('todo')?.map((r) => r.key)).toEqual(['a']);
    expect(rows.map((r) => r.key)).toEqual(['a', 'b', 'c', 'd']);
  });

  it('matches all terms across tags and properties and never projects inherited values', () => {
    const view = projectBlocks(
      rows,
      {
        ...defaultBlockViewConfig(),
        query: '  10   PRIORITY ',
        group: 'field:constructor',
      },
      'en'
    );
    expect(view.groups.get('')?.map((r) => r.key)).toEqual(['b']);
  });

  it('reserves every slot covered by a moved card without changing the other saved locations', () => {
    const board = placeBlockCards([
      { ...rows[0], position: { x: 140, y: 110 } },
      rows[1],
      rows[2],
      rows[3],
    ]);
    expect(board.positions.get('a')).toEqual({ x: 140, y: 110 });
    expect(board.positions.get('b')).toEqual({ x: 552, y: 24 });
    expect(board.positions.get('d')).toEqual({ x: 552, y: 224 });
    expect(offsetCard({ x: 140, y: 110 }, -170.4, 4.7)).toEqual({
      x: 0,
      y: 115,
    });
  });
});

import { $receiveWorkspace } from '@core/component/LexicalMarkdown/collaboration/workspace-state';
import {
  $projectRow,
  $readProperties,
  $readWorkspace,
  type BlockData,
  editBlockData,
  splitTags,
  validateBlockData,
  withTemplates,
} from './block-data';

describe('document block metadata', () => {
  function session() {
    const editor = createEditor();
    editor.update(
      () => {
        const node = $createParagraphNode().append($createTextNode('Before'));
        $setId(node, 'stable');
        $getRoot().append(node);
      },
      { discrete: true }
    );
    const [row] = editor.getEditorState().read($readBlockOutline);
    return { editor, row };
  }

  it('rejects an invalid field without committing part of a tag template', () => {
    const { editor, row } = session();
    const json = editor.getEditorState().toJSON();
    const changed = editBlockData(editor, () => true, {
      kind: 'properties',
      row,
      before: { tags: [], fields: [] },
      template: { views: [], templates: [] },
      value: {
        tags: ['Milestone'],
        fields: [{ name: 'target', type: 'date', value: '2027-02-29' }],
      },
    });
    expect(changed).toBe(false);
    expect(editor.getEditorState().toJSON()).toEqual(json);
    expect(
      validateBlockData({
        tags: [],
        fields: [
          { name: 'X', type: 'text', value: 'a' },
          { name: ' X ', type: 'number', value: '42' },
        ],
      })
    ).toBeUndefined();
  });

  it('persists fields through serialization, strips values from templates, and refuses stale writes', () => {
    const { editor, row } = session();
    const initial = { tags: [], fields: [] };
    const value: BlockData = {
      tags: splitTags('#Задача,Задача'),
      fields: [{ name: '__proto__', type: 'number', value: '15.5' }],
    };
    const change = {
      kind: 'properties' as const,
      row,
      before: initial,
      template: { views: [], templates: [] },
      value,
    };
    expect(editBlockData(editor, () => false, change)).toBe(false);
    expect(editBlockData(editor, () => true, change)).toBe(true);
    expect(editBlockData(editor, () => true, change)).toBe(false);
    const restored = createEditor();
    restored.setEditorState(
      restored.parseEditorState(editor.getEditorState().toJSON())
    );
    restored.getEditorState().read(() => {
      const [next] = $readBlockOutline();
      expect($readProperties(next)).toEqual(value);
      expect(Object.entries($projectRow(next).fields)).toEqual([
        ['__proto__', '15.5'],
      ]);
      expect(
        withTemplates(
          { tags: ['Задача'], fields: [] },
          $readWorkspace()?.templates ?? []
        ).fields
      ).toEqual([{ name: '__proto__', type: 'number', value: '' }]);
    });
  });

  it('applies saved views to another root, handles removal, and keeps text unchanged', () => {
    const { editor } = session();
    const { editor: peer } = session();
    const initial = { views: [], templates: [] };
    const value = {
      views: [{ name: 'My view', config: defaultBlockViewConfig() }],
      templates: [],
    };
    expect(
      editBlockData(editor, () => true, {
        kind: 'workspace',
        before: initial,
        value,
      })
    ).toBe(true);
    const receive = () =>
      peer.update(
        () => $receiveWorkspace(editor.getEditorState().toJSON().root.$),
        { discrete: true }
      );
    receive();
    expect(peer.getEditorState().read($readWorkspace)).toEqual(value);
    expect(
      editBlockData(editor, () => true, {
        kind: 'workspace',
        before: value,
        value: initial,
      })
    ).toBe(true);
    receive();
    expect(peer.getEditorState().read($readWorkspace)).toEqual(initial);
    expect(peer.getEditorState().read(() => $getRoot().getTextContent())).toBe(
      'Before'
    );
  });
});
