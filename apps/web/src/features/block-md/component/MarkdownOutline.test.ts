import { $createCodeNode, CodeNode } from '@lexical/code';
import {
  $createListItemNode,
  $createListNode,
  ListItemNode,
  ListNode,
} from '@lexical/list';
import {
  $createHeadingNode,
  $createQuoteNode,
  HeadingNode,
  QuoteNode,
} from '@lexical/rich-text';
import {
  $createTableNodeWithDimensions,
  TableCellNode,
  TableNode,
  TableRowNode,
} from '@lexical/table';
import { $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createLineBreakNode,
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
  $outlineObject,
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
  it('creates the first paragraph in a whitespace-only document', () => {
    const editor = createEditor();
    editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append($createTextNode(' \t ')),
          $createParagraphNode().append($createTextNode('\u00a0'))
        );
      },
      { discrete: true }
    );
    expect(editor.getEditorState().read($readBlockOutline)).toEqual([]);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'first',
        text: 'First paragraph',
      })
    ).toBe(true);
    expect(
      editor
        .getEditorState()
        .read(() => $getRoot().getFirstChildOrThrow().getTextContent())
    ).toBe('First paragraph');
    expect(
      editor
        .getEditorState()
        .read($readBlockOutline)
        .map((row) => row.text)
    ).toEqual(['First paragraph']);
    const saved = editor.getEditorState().toJSON();
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'first',
        text: 'Replacement',
      })
    ).toBe(false);
    expect(editor.getEditorState().toJSON()).toEqual(saved);
  });

  it('preserves non-text paragraph children when the outline is empty', () => {
    const editor = createEditor();
    editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append($createLineBreakNode())
        );
      },
      { discrete: true }
    );
    expect(editor.getEditorState().read($readBlockOutline)).toEqual([]);
    const saved = editor.getEditorState().toJSON();
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'first',
        text: 'Replacement',
      })
    ).toBe(false);
    expect(editor.getEditorState().toJSON()).toEqual(saved);
  });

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
import { LoroDoc } from 'loro-crdt';
import {
  $projectRow,
  $readProperties,
  $readWorkspace,
  type BlockData,
  editBlockData,
  splitTags,
  templateColumns,
  validateBlockData,
  validateWorkspace,
  type Workspace,
  withTemplates,
} from './block-data';
import { blockQueryRequest, WORKSPACE_ROW_LIMIT } from './block-query';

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

  it('keeps independently merged metadata readable and editable without permitting further growth', () => {
    const left = new LoroDoc();
    function write(
      doc: LoroDoc,
      group: 'blockField' | 'blockTag',
      name: string,
      value: unknown,
      index: number
    ) {
      doc
        .getMap('metadata')
        .set(
          group + '-' + encodeURIComponent(JSON.stringify(name)),
          JSON.stringify([index, value])
        );
    }
    function open(bag: Record<string, unknown>) {
      const { editor } = session();
      const snapshot = editor.getEditorState().toJSON();
      const paragraph = snapshot.root.children[0];
      paragraph.$ = { ...paragraph.$, ...bag };
      editor.setEditorState(editor.parseEditorState(snapshot));
      const [row] = editor.getEditorState().read($readBlockOutline);
      const read = () =>
        editor.getEditorState().read(() => $readProperties(row));
      return { editor, row, read };
    }
    for (let i = 0; i < 63; i++)
      write(
        left,
        'blockField',
        'F' + i,
        { name: 'F' + i, type: 'text', value: String(i) },
        i
      );
    for (let i = 0; i < 31; i++) write(left, 'blockTag', 'T' + i, 'T' + i, i);
    left.commit();
    const right = left.fork();
    try {
      for (const [i, doc] of [left, right].entries()) {
        write(
          doc,
          'blockField',
          'New' + i,
          { name: 'New' + i, type: 'text', value: 'peer' + i },
          63
        );
        write(doc, 'blockTag', 'New' + i, 'New' + i, 31);
        doc.commit();
        const authored = open(doc.getMap('metadata').toJSON()).read();
        if (!authored) throw new Error('Missing authored metadata');
        expect(validateBlockData(authored)).toBeDefined();
      }
      const packet = left.export({ mode: 'update' });
      left.import(right.export({ mode: 'update' }));
      right.import(packet);
      const bag = left.getMap('metadata').toJSON();
      expect(right.getMap('metadata').toJSON()).toEqual(bag);
      const { editor, row, read } = open(bag);
      const merged = read();
      expect(merged?.fields).toHaveLength(65);
      expect(merged?.tags).toHaveLength(33);
      expect(
        editor.getEditorState().read(() => $projectRow(row)).fields
      ).toMatchObject({ New0: 'peer0', New1: 'peer1' });
      if (!merged) throw new Error('Missing merged metadata');
      expect(validateBlockData(merged)).toBeUndefined();
      const before = editor.getEditorState().toJSON();
      for (const value of [
        {
          ...merged,
          fields: [
            ...merged.fields,
            { name: 'More', type: 'text' as const, value: '' },
          ],
        },
        { ...merged, tags: [...merged.tags, 'More'] },
      ]) {
        expect(
          editBlockData(editor, () => true, {
            kind: 'properties',
            row,
            before: merged,
            value,
          })
        ).toBe(false);
        expect(editor.getEditorState().toJSON()).toEqual(before);
      }
      const edited = {
        ...merged,
        fields: merged.fields.map((field, index) =>
          index ? field : { ...field, value: 'edited' }
        ),
      };
      expect(
        editBlockData(editor, () => true, {
          kind: 'properties',
          row,
          before: merged,
          value: edited,
        })
      ).toBe(true);
      expect(read()).toEqual(edited);
      expect(
        editBlockData(editor, () => true, {
          kind: 'properties',
          row,
          before: merged,
          value: merged,
        })
      ).toBe(false);
      const reduced = {
        tags: edited.tags.slice(0, 32),
        fields: edited.fields.slice(0, 64),
      };
      expect(
        editBlockData(editor, () => true, {
          kind: 'properties',
          row,
          before: edited,
          value: reduced,
        })
      ).toBe(true);
      expect(read()).toEqual(reduced);
      expect(
        editBlockData(editor, () => true, {
          kind: 'properties',
          row,
          before: reduced,
          value: edited,
        })
      ).toBe(false);
      expect(read()).toEqual(reduced);
    } finally {
      left.free();
      right.free();
    }
  });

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

  it('gives a tag that extends another its parent’s fields, then its own, and keeps only its own in its template', () => {
    const { editor, row } = session();
    const company = {
      tag: 'Компания',
      columns: [
        { name: 'Сайт', type: 'text' as const },
        { name: 'Сотрудники', type: 'number' as const },
      ],
    };
    expect(
      editBlockData(editor, () => true, {
        kind: 'workspace',
        before: { views: [], templates: [] },
        value: { views: [], templates: [company] },
      })
    ).toBe(true);
    const value: BlockData = {
      tags: ['Стартап'],
      fields: [
        { name: 'Сайт', type: 'text', value: '' },
        { name: 'Сотрудники', type: 'number', value: '' },
        { name: 'Инвестиции', type: 'number', value: '' },
        { name: 'Стадия развития', type: 'text', value: '' },
      ],
    };
    expect(
      editBlockData(editor, () => true, {
        kind: 'properties',
        row,
        before: { tags: [], fields: [] },
        value,
        template: { views: [], templates: [company] },
        extends: 'Компания',
      })
    ).toBe(true);

    editor.getEditorState().read(() => {
      const templates = $readWorkspace()?.templates ?? [];
      expect(templates.find((t) => t.tag === 'Стартап')).toEqual({
        tag: 'Стартап',
        extends: 'Компания',
        columns: [
          { name: 'Инвестиции', type: 'number' },
          { name: 'Стадия развития', type: 'text' },
        ],
      });
      expect(
        withTemplates({ tags: ['Стартап'], fields: [] }, templates).fields.map(
          (f) => f.name
        )
      ).toEqual(['Сайт', 'Сотрудники', 'Инвестиции', 'Стадия развития']);
      // A field added to the parent later reaches the child.
      const grown = templates.map((t) =>
        t.tag === 'Компания'
          ? {
              ...t,
              columns: [...t.columns, { name: 'Город', type: 'text' as const }],
            }
          : t
      );
      expect(templateColumns(grown, 'Стартап').map((c) => c.name)).toContain(
        'Город'
      );
    });
  });

  it('reads templates saved before inheritance, and refuses a tag that extends itself', () => {
    const legacy = {
      views: [],
      templates: [{ tag: 'Задача', columns: [{ name: 'Срок', type: 'date' }] }],
    };
    expect(validateWorkspace(legacy as Workspace)).toEqual(legacy);
    expect(
      templateColumns(legacy.templates as Workspace['templates'], 'Задача')
    ).toEqual([{ name: 'Срок', type: 'date' }]);
    const looped: Workspace = {
      views: [],
      templates: [
        { tag: 'A', extends: 'B', columns: [{ name: 'a', type: 'text' }] },
        { tag: 'B', extends: 'A', columns: [{ name: 'b', type: 'text' }] },
      ],
    };
    expect(validateWorkspace(looped)).toBeUndefined();
    expect(
      validateWorkspace({
        views: [],
        templates: [{ tag: 'A', extends: 'A', columns: [] }],
      })
    ).toBeUndefined();
    // Concurrent edits can still merge into a loop; reading stops at it.
    expect(templateColumns(looped.templates, 'A').map((c) => c.name)).toEqual([
      'b',
      'a',
    ]);
    // A merged loop does not block other writes, and changing a parent in it
    // repairs it.
    const viewAdded = {
      ...looped,
      views: [{ name: 'All', config: defaultBlockViewConfig() }],
    };
    expect(validateWorkspace(viewAdded, looped)).toEqual(viewAdded);
    const repaired: Workspace = {
      views: [],
      templates: [
        looped.templates[0],
        { ...looped.templates[1], extends: undefined },
      ],
    };
    expect(validateWorkspace(repaired, looped)).toBeDefined();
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

  it('reopens a saved view of unfinished tasks from every document as the same query', () => {
    const { editor } = session();
    const { editor: peer } = session();
    const config = {
      ...defaultBlockViewConfig(),
      scope: 'workspace' as const,
      tag: 'Задача',
      group: 'field:Состояние',
      rules: {
        match: 'all' as const,
        formulas: [],
        conditions: [
          {
            column: 'field:Состояние',
            op: 'equals' as const,
            value: 'В работе',
          },
        ],
      },
    };
    const value = {
      views: [{ name: 'Незавершённые задачи', config }],
      templates: [],
    };
    expect(
      editBlockData(editor, () => true, {
        kind: 'workspace',
        before: { views: [], templates: [] },
        value,
      })
    ).toBe(true);
    peer.update(
      () => $receiveWorkspace(editor.getEditorState().toJSON().root.$),
      { discrete: true }
    );
    const reopened = peer.getEditorState().read($readWorkspace)?.views[0];
    expect(reopened?.config).toEqual(config);
    expect(reopened && blockQueryRequest(reopened.config)).toEqual({
      tags: ['Задача'],
      fields: [
        {
          name: 'Состояние',
          op: 'any_of',
          values: ['В работе'],
          orDerived: true,
        },
      ],
      limit: WORKSPACE_ROW_LIMIT,
    });
  });
});

import { arithmeticField } from '@app/lib/utils/arithmetic';
import {
  type BlockRules,
  conditionsMatchFields,
  rulesSchema,
} from './block-rules';

describe('computed document columns', () => {
  const rules: BlockRules = {
    match: 'all',
    formulas: [{ name: 'Total', expression: '({Unit price} - 0.5) * {Count}' }],
    conditions: [],
  };
  const view = { ...defaultBlockViewConfig(), rules, sort: 'calc:Total' };
  const start: BlockViewRow = {
    id: 'a',
    key: 'a',
    depth: 0,
    heading: false,
    hasChildren: false,
    text: 'one',
    tags: [],
    fields: { 'Unit price': '10.5', Count: '-2', Total: '900' },
    fieldTypes: { 'Unit price': 'number', Count: 'number', Total: 'text' },
  };
  const rows = [
    start,
    { ...start, key: 'b', fields: { ...start.fields, Count: '0' } },
    { ...start, key: 'c', fields: { ...start.fields, Count: '-12' } },
    { ...start, key: 'd', fields: { ...start.fields, Count: '' } },
    {
      ...start,
      key: 'e',
      fieldTypes: { ...start.fieldTypes, Count: 'text' as const },
    },
  ];
  it('sorts signed results without conflating zero, untyped data or an empty field', () => {
    const result = projectBlocks(rows, view, 'en').visible;
    expect(result.map((r) => r.calculations?.Total)).toEqual([
      -120,
      -20,
      0,
      null,
      null,
    ]);
    expect(result[1].fields.Total).toBe('900');
    expect(start.calculations).toBeUndefined();
    expect(
      projectBlocks(rows, { ...view, descending: true }, 'en').visible.map(
        (r) => r.key
      )
    ).toEqual(['b', 'a', 'c', 'd', 'e']);
  });
  it('rejects invalid syntax and fails closed for undefined intermediate results', () => {
    for (const expression of [
      '{Count} +',
      'alert(1)',
      '1 0',
      '2{Count}',
      '1'.repeat(257),
    ]) {
      expect(
        rulesSchema.safeParse({
          ...rules,
          formulas: [{ name: 'X', expression }],
        }).success
      ).toBe(false);
    }
    const formulas = [
      '1 / (1 / 0)',
      '{missing}',
      '1e300*1e15',
      '-{Count}*3+2',
    ].map((expression, i) => ({ name: String(i), expression }));
    const result = projectBlocks(
      [start],
      { ...view, rules: { ...rules, formulas } },
      'en'
    ).visible[0];
    expect(Object.values(result.calculations ?? {})).toEqual([
      null,
      null,
      null,
      8,
    ]);
  });
  it('calculates fields containing reference delimiters without changing their names', () => {
    const row = {
      ...start,
      fields: { 'a}b': '4', '{unit}': '2', 'path\\name': '3' },
      fieldTypes: {
        'a}b': 'number',
        '{unit}': 'number',
        'path\\name': 'number',
      } as const,
    };
    const expression =
      arithmeticField('a}b') +
      ' * ' +
      arithmeticField('{unit}') +
      ' + ' +
      arithmeticField('path\\name');
    const next = { ...rules, formulas: [{ name: 'Value', expression }] };
    expect(rulesSchema.safeParse(next).success).toBe(true);
    expect(
      projectBlocks([row], { ...view, rules: next }, 'en').visible[0]
        .calculations?.Value
    ).toBe(11);
    expect(row.fields).toEqual({
      'a}b': '4',
      '{unit}': '2',
      'path\\name': '3',
    });
  });
  it('validates typed equality and preserves a condition whose property is temporarily absent', () => {
    const base: BlockRules = {
      match: 'all',
      formulas: [],
      conditions: [{ column: 'field:Price', op: 'equals', value: 'abc' }],
    };
    const typed = [
      {
        fields: { Price: '3', Due: '2026-02-28', Label: 'abc', Done: 'false' },
        fieldTypes: {
          Price: 'number',
          Due: 'date',
          Label: 'text',
          Done: 'checkbox',
        } as const,
      },
    ];
    expect(conditionsMatchFields(base, typed)).toBe(false);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [{ column: 'field:Price', op: 'equals', value: '-1.e2' }],
        },
        typed
      )
    ).toBe(true);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [
            { column: 'field:Due', op: 'equals', value: '2026-02-30' },
          ],
        },
        typed
      )
    ).toBe(false);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [
            { column: 'field:Due', op: 'equals', value: '2026-02-28' },
          ],
        },
        typed
      )
    ).toBe(true);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [{ column: 'field:Removed', op: 'gt', value: '5' }],
        },
        typed
      )
    ).toBe(true);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [{ column: 'field:Label', op: 'gt', value: '5' }],
        },
        typed
      )
    ).toBe(false);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [{ column: 'field:Price', op: 'empty', value: '' }],
        },
        typed
      )
    ).toBe(true);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [{ column: 'field:Done', op: 'equals', value: 'yes' }],
        },
        typed
      )
    ).toBe(false);
    expect(
      conditionsMatchFields(
        {
          ...base,
          conditions: [{ column: 'field:Done', op: 'equals', value: 'true' }],
        },
        typed
      )
    ).toBe(true);
    const mixed = [...typed, { fields: { Price: 'abc' }, fieldTypes: {} }];
    expect(conditionsMatchFields(base, mixed)).toBe(true);
    const matching = projectBlocks(
      mixed.map((row, index) => ({
        ...start,
        ...row,
        fieldTypes: row.fieldTypes ?? {},
        key: String(index),
      })),
      { ...view, rules: base },
      'en'
    );
    expect(matching.visible.map((row) => row.key)).toEqual(['1']);
  });
  it('preserves literal backslashes in persisted field references', () => {
    const single = String.raw`a\b`;
    const double = String.raw`a\\b`;
    const row = {
      ...start,
      fields: { [single]: '2', [double]: '7' },
      fieldTypes: { [single]: 'number', [double]: 'number' } as const,
    };
    const formulas = [
      { name: 'Legacy', expression: `{${single}} * 10 + {${double}}` },
      {
        name: 'Quoted',
        expression: `${arithmeticField(single)} * 10 + ${arithmeticField(double)}`,
      },
    ];
    const next = { ...rules, formulas };
    expect(rulesSchema.safeParse(next).success).toBe(true);
    expect(
      projectBlocks([row], { ...view, rules: next }, 'en').visible[0]
        .calculations
    ).toEqual({ Legacy: 27, Quoted: 27 });
    for (const expression of [
      '["bad\\q"]',
      '["missing"',
      '[0]',
      '["x", "y"]',
      '["bad\u0000x"]',
      '["bad\nx"]',
      '["bad\u001fx"]',
    ]) {
      expect(
        rulesSchema.safeParse({
          ...rules,
          formulas: [{ name: 'X', expression }],
        }).success
      ).toBe(false);
    }
  });
  it('filters calculated fields with all or any conditions without resurrecting untagged rows', () => {
    const conditions: BlockRules['conditions'] = [
      { column: 'calc:Total', op: 'gt', value: '-25' },
      { column: 'field:Count', op: 'lt', value: '-1' },
    ];
    const filtered = projectBlocks(
      rows,
      { ...view, rules: { ...rules, conditions } },
      'en'
    );
    expect(filtered.visible.map((r) => r.key)).toEqual(['a']);
    const either = projectBlocks(
      rows,
      { ...view, rules: { ...rules, conditions, match: 'any' } },
      'en'
    );
    expect(either.visible.map((r) => r.key)).toEqual(['c', 'a', 'b']);
    expect(
      projectBlocks(
        rows,
        {
          ...view,
          tag: 'absent',
          rules: { ...rules, conditions, match: 'any' },
        },
        'en'
      ).visible
    ).toEqual([]);
  });
  it('keeps older tabs readable with calculated tabs across an editor reload', () => {
    const editor = createEditor();
    editor.update(() => $getRoot().append($createParagraphNode()), {
      discrete: true,
    });
    const value = {
      views: [
        { name: 'Plain', config: defaultBlockViewConfig() },
        { name: 'Costs', config: view },
      ],
      templates: [],
    };
    expect(
      editBlockData(editor, () => true, {
        kind: 'workspace',
        before: { views: [], templates: [] },
        value,
      })
    ).toBe(true);
    const next = createEditor();
    next.setEditorState(
      next.parseEditorState(editor.getEditorState().toJSON())
    );
    expect(next.getEditorState().read($readWorkspace)).toEqual(value);
  });
});

import { $readBlockReferences } from './block-references';

describe('live block references', () => {
  it('reprojects live text and backlinks after reorder and reopen, including a cycle', () => {
    const editor = createEditor();
    editor.update(
      () => {
        for (const id of ['source', 'target', 'other']) {
          const node = $createParagraphNode().append($createTextNode('Same'));
          $setId(node, id);
          $getRoot().append(node);
        }
      },
      { discrete: true }
    );
    const [row, target] = editor.getEditorState().read($readBlockOutline);
    const change = { kind: 'link' as const, row, target };
    expect(editBlockData(editor, () => false, change)).toBe(false);
    expect(editBlockData(editor, () => true, { ...change, target: row })).toBe(
      false
    );
    expect(editBlockData(editor, () => true, change)).toBe(true);
    expect(editBlockData(editor, () => true, change)).toBe(false);
    expect(
      editBlockData(editor, () => true, { ...change, row: target, target: row })
    ).toBe(true);
    editor.update(
      () => {
        const [, second] = $getRoot().getChildren();
        const leaf = $getRoot().getAllTextNodes()[1];
        if ($isTextNode(leaf)) leaf.setTextContent('New label');
        $getRoot().append(second);
      },
      { discrete: true }
    );
    const reopened = createEditor();
    reopened.setEditorState(
      reopened.parseEditorState(editor.getEditorState().toJSON())
    );
    const graph = reopened
      .getEditorState()
      .read(() => $readBlockReferences($readBlockOutline()));
    expect(graph.edges).toHaveLength(2);
    expect(graph.incoming.get('target')).toEqual(['source']);
    expect(graph.outgoing.get('target')).toEqual(['source']);
    expect(graph.byId.get('target')?.text).toBe('New label');
    expect(graph.order.get('target')).toBe(3);
    expect(graph.incoming.has('other')).toBe(false);
    expect(editBlockData(reopened, () => true, change)).toBe(false);
  });

  it('never resolves a duplicate ID or a deleted destination by label, and removes a dangling link through its surviving endpoint', () => {
    const editor = createEditor();
    editor.update(
      () => {
        const source = $createParagraphNode().append($createTextNode('First'));
        const target = $createParagraphNode().append($createTextNode('Second'));
        $setId(source, 'a');
        $setId(target, 'b');
        $getRoot().append(source, target);
      },
      { discrete: true }
    );
    const [row, target] = editor.getEditorState().read($readBlockOutline);
    const graph = () =>
      editor
        .getEditorState()
        .read(() => $readBlockReferences($readBlockOutline()));
    expect(
      editBlockData(editor, () => true, { kind: 'link', row, target })
    ).toBe(true);
    editor.update(
      () => {
        const clone = $createParagraphNode().append($createTextNode('Second'));
        $setId(clone, 'c');
        $setId(clone.getFirstChildOrThrow(), 'b');
        $getRoot().append(clone);
      },
      { discrete: true }
    );
    expect(graph().edges).toEqual([]);
    expect(graph().byId.has('b')).toBe(false);
    expect(graph().outgoing.get('a')).toEqual(['b']);
    editor.update(
      () => {
        const [, destination] = $getRoot().getChildren();
        destination.remove();
      },
      { discrete: true }
    );
    const [source, other] = editor.getEditorState().read($readBlockOutline);
    expect(graph().edges).toEqual([]);
    const unlink = {
      kind: 'unlink' as const,
      row: source,
      edge: { source: 'a', target: 'b' },
    };
    expect(editBlockData(editor, () => true, { ...unlink, row: other })).toBe(
      false
    );
    expect(editBlockData(editor, () => false, unlink)).toBe(false);
    expect(editBlockData(editor, () => true, unlink)).toBe(true);
    expect(graph().outgoing.size).toBe(0);
    expect(editor.getEditorState().read($readBlockOutline)).toEqual([
      source,
      other,
    ]);
  });
});

import { boardConnections, cardsInWindow, connectorPath } from './block-board';

describe('document board', () => {
  it('draws links through narrow horizontal, vertical and diagonal gaps', () => {
    const bounds = { left: -100, top: -100, right: 1000, bottom: 1000 };
    for (const point of [
      { x: 243, y: 0 },
      { x: 0, y: 179 },
      { x: 242, y: 177 },
    ]) {
      const positions = new Map([
        ['a', { x: 0, y: 0 }],
        ['b', point],
      ]);
      expect(
        connectorPath([{ from: 'a', to: 'b' }], positions, bounds)
      ).not.toBe('');
    }
  });

  it('suppresses links when card rectangles touch or overlap', () => {
    const bounds = { left: -100, top: -100, right: 1000, bottom: 1000 };
    for (const point of [
      { x: 240, y: 0 },
      { x: 0, y: 176 },
      { x: 240, y: 176 },
      { x: 239, y: 175 },
    ]) {
      const positions = new Map([
        ['a', { x: 0, y: 0 }],
        ['b', point],
      ]);
      expect(connectorPath([{ from: 'a', to: 'b' }], positions, bounds)).toBe(
        ''
      );
    }
  });

  const seed: BlockViewRow = {
    id: 'a',
    key: '0',
    text: 'Same',
    tags: [],
    depth: 0,
    heading: false,
    hasChildren: false,
    fields: {},
  };
  const rows = [
    seed,
    { ...seed, key: '1', id: 'b' },
    { ...seed, key: '2', id: 'c' },
    { ...seed, key: '3', id: 'd' },
  ];
  const positions = new Map([
    ['0', { x: 0, y: 0 }],
    ['1', { x: 8000, y: 0 }],
    ['2', { x: 7850, y: 1900 }],
    ['3', { x: 8110, y: 0 }],
  ]);
  it('keeps clipped, focused and dragged cards without reviving filtered results', () => {
    const bounds = { left: 8000, top: 2000, right: 8200, bottom: 2200 };
    expect(cardsInWindow(rows, positions, bounds, '0', '3')).toEqual([
      rows[0],
      rows[2],
      rows[3],
    ]);
    expect(cardsInWindow(rows.slice(1), positions, bounds, '0')).toEqual([
      rows[2],
    ]);
  });

  it('uses stable endpoints across the viewport, suppressing hidden and overlapping links', () => {
    const bounds = { left: 3900, top: 0, right: 4100, bottom: 200 };
    const edges = [{ source: 'a', target: 'b' }];
    const links = boardConnections(rows, edges);
    expect(boardConnections(rows.slice(1), edges)).toEqual([]);
    expect(connectorPath(links, positions, bounds)).not.toBe('');
    expect(
      connectorPath(links, positions, bounds, {
        key: '1',
        point: { x: 110, y: 0 },
      })
    ).toBe('');
    expect(
      connectorPath(
        links,
        positions,
        { ...bounds, left: 0 },
        { key: '1', point: { x: 110, y: 0 } }
      )
    ).toBe('');
  });
});

import { $readMarginNotes, locatePhrase, noteAnchor } from './block-notes';

describe('margin notes', () => {
  it('keeps an exact phrase as text moves and declines ambiguous or changed targets', () => {
    const phrase = noteAnchor('A 🌿 word', 2, 4)!;
    expect(locatePhrase('Longer 🌿 word', phrase)).toEqual({
      start: 7,
      phrase: '🌿',
    });
    expect(locatePhrase('A 🌿 now', phrase)).toEqual({
      start: 2,
      phrase: '🌿',
    });
    expect(locatePhrase('A 🌿 and 🌿 word', phrase)).toBeUndefined();
    expect(locatePhrase('A 🥑 word', phrase)).toBeUndefined();
    expect(noteAnchor('A 🌿 word', 1, 2)).toBeUndefined();
    const repeated = noteAnchor('act and act', 8, 11)!;
    expect(locatePhrase('act and act', repeated)).toEqual({
      start: 8,
      phrase: 'act',
    });
    expect(locatePhrase('act', repeated)).toBeUndefined();
  });

  it('leaves a detached note for review and rejects stale edits and read-only deletion', () => {
    const editor = createEditor();
    editor.update(
      () => {
        const block = $createParagraphNode().append(
          $createTextNode('green tree')
        );
        $setId(block, 'anchor');
        $getRoot().append(block);
      },
      { discrete: true }
    );
    const [row] = editor.getEditorState().read($readBlockOutline);
    const entry = {
      id: 'a',
      block: 'anchor',
      body: 'Example',
      anchor: noteAnchor('green tree', 6, 10),
    };
    expect(
      editBlockData(editor, () => true, {
        kind: 'note',
        change: { row, value: entry },
      })
    ).toBe(true);
    expect(
      JSON.stringify(editor.getEditorState().toJSON().root.$)
    ).not.toContain('tree');
    expect(
      editor.getEditorState().read($readMarginNotes)[0].phrase?.phrase
    ).toBe('tree');
    editor.update(
      () => {
        $getRoot()
          .clear()
          .append($createParagraphNode().append($createTextNode('green tree')));
      },
      { discrete: true }
    );
    const [detached] = editor.getEditorState().read($readMarginNotes);
    expect(detached.row).toBeUndefined();
    expect(detached.entry.body).toBe('Example');
    expect(
      editBlockData(editor, () => true, {
        kind: 'note',
        change: { before: { ...entry, body: 'Old' } },
      })
    ).toBe(false);
    expect(
      editBlockData(editor, () => false, {
        kind: 'note',
        change: { before: entry },
      })
    ).toBe(false);
    expect(
      editBlockData(editor, () => true, {
        kind: 'note',
        change: { before: entry },
      })
    ).toBe(true);
    expect(editor.getEditorState().read($readMarginNotes)).toEqual([]);
  });
});

import { $writeBlockNote } from '@core/component/LexicalMarkdown/collaboration/workspace-state';

it('isolates corrupt notes and refuses ambiguous source ids or replacement of unreadable data', () => {
  const editor = createEditor();
  editor.update(
    () => {
      const leaf = $createTextNode('first');
      const block = $createParagraphNode().append(leaf);
      $setId(block, 'target');
      $setId(leaf, 'target');
      $getRoot().append(block);
      $writeBlockNote('invalid', {
        id: 'other',
        block: 'target',
        body: 'wrong key',
      });
      $writeBlockNote('unexpected', 'unexpected');
      $writeBlockNote('good', { id: 'good', block: 'target', body: 'visible' });
    },
    { discrete: true }
  );
  const notes = editor.getEditorState().read($readMarginNotes);
  expect(notes.map((n) => n.entry.id)).toEqual(['good']);
  expect(notes[0].row).toBeUndefined();
  const [row] = editor.getEditorState().read($readBlockOutline);
  expect(
    editBlockData(editor, () => true, {
      kind: 'note',
      change: { row, value: { id: 'new', block: 'target', body: 'ambiguous' } },
    })
  ).toBe(false);
  editor.update(
    () => {
      const leaf = $getRoot().getAllTextNodes()[0];
      $setId(leaf, 'unique');
    },
    { discrete: true }
  );
  expect(
    editBlockData(editor, () => true, {
      kind: 'note',
      change: {
        row,
        value: { id: 'invalid', block: 'target', body: 'changed' },
      },
    })
  ).toBe(false);
  expect(
    editBlockData(editor, () => true, {
      kind: 'note',
      change: { row, value: { id: 'new', block: 'target', body: 'new' } },
    })
  ).toBe(true);
  expect(
    editor
      .getEditorState()
      .read($readMarginNotes)
      .map((n) => n.entry.id)
  ).toEqual(['good', 'new']);
});

describe('outline and workspace review regressions', () => {
  it.each(['bullet', 'number', 'check'] as const)(
    'indents and outdents the first %s item with its complete subtree',
    (kind) => {
      const editor = createEditor({ nodes: [ListNode, ListItemNode] });
      const items: ListItemNode[] = [];
      editor.update(
        () => {
          for (const [index, label] of [
            'parent',
            'child',
            'grandchild',
            'after',
          ].entries()) {
            const item = $createListItemNode(index % 2 === 0).append(
              $createTextNode(label)
            );
            $setId(item, label);
            items.push(item);
          }
          $getRoot().append($createListNode(kind).append(...items));
          items[1].setIndent(1);
          items[2].setIndent(2);
        },
        { discrete: true }
      );
      const state = () => editor.getEditorState().read($readBlockOutline);
      const indents = () =>
        editor
          .getEditorState()
          .read(() => items.map((item) => item.getIndent()));
      const flags = () =>
        editor
          .getEditorState()
          .read(() => items.map((item) => item.getChecked()));
      const before = state().map((row) => [row.id, row.text]);
      const snapshot = editor.getEditorState().toJSON();
      const checked = flags();
      expect(state().map((row) => row.depth)).toEqual([0, 1, 2, 0]);
      expect(indents()).toEqual([0, 1, 2, 0]);
      expect(
        editor.getEditorState().read(() => $outlineOptions(state()[0])?.indent)
      ).toBe(true);
      for (const [direction, expected] of [
        ['indent', [1, 2, 3, 0]],
        ['indent', [2, 3, 4, 0]],
        ['outdent', [1, 2, 3, 0]],
        ['outdent', [0, 1, 2, 0]],
      ] as const) {
        expect(
          applyOutlineChange(editor, () => true, {
            type: 'move',
            row: state()[0],
            direction,
          })
        ).toBe(true);
        // The outline hides empty wrappers with no preceding parent. Physical
        // indentation, not its normalized display depth, proves the move.
        expect(indents()).toEqual(expected);
        expect(state().map((row) => row.depth)).toEqual([0, 1, 2, 0]);
        expect(state().map((row) => [row.id, row.text])).toEqual(before);
        expect(flags()).toEqual(checked);
        expect(
          editor
            .getEditorState()
            .read(() => items.every((item) => item.isAttached()))
        ).toBe(true);
      }
      expect(editor.getEditorState().toJSON()).toEqual(snapshot);
    }
  );

  it('moves a peer above the previous nested subtree without separating its child', () => {
    const editor = createEditor({ nodes: [ListNode, ListItemNode] });
    editor.update(
      () => {
        const items = ['A', 'B', 'C'].map((label) => {
          const item = $createListItemNode().append($createTextNode(label));
          $setId(item, label);
          return item;
        });
        $getRoot().append($createListNode('bullet').append(...items));
        items[1].setIndent(1);
      },
      { discrete: true }
    );
    const state = () => editor.getEditorState().read($readBlockOutline);
    expect(state().map((row) => [row.id, row.depth])).toEqual([
      ['A', 0],
      ['B', 1],
      ['C', 0],
    ]);
    const last = state()[2];
    expect(editor.getEditorState().read(() => $outlineOptions(last)?.up)).toBe(
      true
    );
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row: last,
        direction: 'up',
      })
    ).toBe(true);
    expect(state().map((row) => [row.id, row.depth])).toEqual([
      ['C', 0],
      ['A', 0],
      ['B', 1],
    ]);
    expect(
      applyOutlineChange(editor, () => true, {
        type: 'move',
        row: last,
        direction: 'down',
      })
    ).toBe(true);
    expect(state().map((row) => [row.id, row.depth])).toEqual([
      ['A', 0],
      ['B', 1],
      ['C', 0],
    ]);
  });

  it.each([
    {
      label: 'tag names',
      templates: [
        { tag: 'Task', columns: [{ name: 'Score', type: 'number' as const }] },
        { tag: ' Task ', columns: [{ name: 'Owner', type: 'text' as const }] },
      ],
    },
    {
      label: 'column names',
      templates: [
        {
          tag: 'Task',
          columns: [
            { name: 'Score', type: 'number' as const },
            { name: ' Score ', type: 'text' as const },
          ],
        },
      ],
    },
  ])(
    'rejects ambiguous template $label without overwriting a record',
    ({ templates }) => {
      const editor = createEditor();
      editor.update(
        () => {
          $getRoot().append(
            $createParagraphNode().append($createTextNode('Unchanged'))
          );
        },
        { discrete: true }
      );
      const initial = { views: [], templates: [] };
      const before = editor.getEditorState().toJSON();
      expect(
        editBlockData(editor, () => true, {
          kind: 'workspace',
          before: initial,
          value: {
            views: [{ name: 'Valid view', config: defaultBlockViewConfig() }],
            templates,
          },
        })
      ).toBe(false);
      expect(editor.getEditorState().toJSON()).toEqual(before);
      expect(editor.getEditorState().read($readWorkspace)).toEqual(initial);
    }
  );
});

describe('$outlineObject', () => {
  it('names each block with the object kind the server registers', () => {
    const editor = createEditor({
      nodes: [HeadingNode, QuoteNode, ListNode, ListItemNode],
    });
    editor.update(
      () => {
        const blocks = [
          $createHeadingNode('h1').append($createTextNode('Title')),
          $createParagraphNode().append($createTextNode('Text')),
          $createQuoteNode().append($createTextNode('Said')),
        ];
        blocks.forEach((block, index) => $setId(block, `b${index}`));
        const item = $createListItemNode().append($createTextNode('Item'));
        const todo = $createListItemNode(false).append($createTextNode('Do'));
        $setId(item, 'item');
        $setId(todo, 'todo');
        $getRoot().append(
          ...blocks,
          $createListNode('bullet').append(item),
          $createListNode('check').append(todo)
        );
      },
      { discrete: true }
    );
    const state = editor.getEditorState();
    const objects = state
      .read($readBlockOutline)
      .map((row) => state.read(() => $outlineObject(row)))
      .filter(Boolean);
    expect(objects).toEqual([
      { nodeId: 'b0', kind: 'heading' },
      { nodeId: 'b1', kind: 'paragraph' },
      { nodeId: 'b2', kind: 'quote' },
      { nodeId: 'item', kind: 'list_item' },
      { nodeId: 'todo', kind: 'task' },
    ]);
  });

  it('names no block whose id is shared, since a link could not find it', () => {
    const editor = createEditor();
    editor.update(
      () => {
        const first = $createParagraphNode().append($createTextNode('One'));
        const second = $createParagraphNode().append($createTextNode('Two'));
        $setId(first, 'same');
        $setId(second, 'same');
        $getRoot().append(first, second);
      },
      { discrete: true }
    );
    const state = editor.getEditorState();
    const [row] = state.read($readBlockOutline);
    expect(state.read(() => $outlineObject(row))).toBeUndefined();
  });
});
