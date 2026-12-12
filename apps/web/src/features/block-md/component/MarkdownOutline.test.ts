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
