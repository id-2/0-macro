import {
  $createListItemNode,
  $createListNode,
  ListItemNode,
  ListNode,
} from '@lexical/list';
import {
  $getId,
  $setId,
  type NodeIdMappings,
  nodeIdPlugin,
} from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getNodeByKeyOrThrow,
  $getRoot,
  $getState,
  $setState,
  createEditor,
  createState,
  type LexicalEditor,
  type LexicalNode,
  ParagraphNode,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import { convertBlockToTask } from './block-object-commands';

/** An editor with the production id plugin and these top-level blocks. */
function editorWith(...blocks: (() => LexicalNode)[]) {
  const editor = createEditor({ nodes: [ListNode, ListItemNode] });
  const mappings: NodeIdMappings = {
    idToNodeKeyMap: new Map(),
    nodeKeyToIdMap: new Map(),
  };
  nodeIdPlugin({
    nodes: [ParagraphNode, ListNode, ListItemNode],
    mappings,
  })(editor);
  editor.update(() => $getRoot().append(...blocks.map((block) => block())), {
    discrete: true,
  });
  return editor;
}

function paragraph(id: string, text: string) {
  return () => {
    const node = $createParagraphNode().append($createTextNode(text));
    $setId(node, id);
    return node;
  };
}

function item(id: string, text: string, checked?: boolean) {
  const node = $createListItemNode(checked).append($createTextNode(text));
  $setId(node, id);
  return node;
}

function keyOf(editor: LexicalEditor, id: string) {
  return editor.getEditorState().read(() => {
    const queue: LexicalNode[] = [$getRoot()];
    while (queue.length) {
      const node = queue.shift()!;
      if ($getId(node) === id) return node.getKey();
      if ('getChildren' in node && typeof node.getChildren === 'function')
        queue.push(...(node.getChildren() as LexicalNode[]));
    }
    throw new Error(`no block ${id}`);
  });
}

/** Each top-level list's type and its items' ids and text. */
function lists(editor: LexicalEditor) {
  return editor.getEditorState().read(() =>
    $getRoot()
      .getChildren()
      .map((block) =>
        block instanceof ListNode
          ? [
              block.getListType(),
              block
                .getChildren()
                .map((child) => `${$getId(child)}:${child.getTextContent()}`),
            ]
          : [block.getType(), `${$getId(block)}:${block.getTextContent()}`]
      )
  );
}

describe('convertBlockToTask', () => {
  it('turns a paragraph into a task that keeps its id under the id plugin', () => {
    const editor = editorWith(
      paragraph('keep', 'Before'),
      paragraph('para1', 'Call back')
    );

    expect(convertBlockToTask(editor, keyOf(editor, 'para1'))).toBe('para1');
    expect(lists(editor)).toEqual([
      ['paragraph', 'keep:Before'],
      ['check', ['para1:Call back']],
    ]);
  });

  it('moves only the chosen list item into a checklist', () => {
    const editor = editorWith(() =>
      $createListNode('bullet').append(
        item('a', 'First'),
        item('b', 'Second'),
        item('c', 'Third')
      )
    );

    expect(convertBlockToTask(editor, keyOf(editor, 'b'))).toBe('b');
    expect(lists(editor)).toEqual([
      ['bullet', ['a:First']],
      ['check', ['b:Second']],
      ['bullet', ['c:Third']],
    ]);
  });

  it('keeps the items nested under a list item with it, and the numbering after it', () => {
    const editor = editorWith(() =>
      $createListNode('number').append(
        item('a', 'First'),
        item('b', 'Second'),
        $createListItemNode().append(
          $createListNode('number').append(item('b1', 'Under second'))
        ),
        item('c', 'Third')
      )
    );

    expect(convertBlockToTask(editor, keyOf(editor, 'b'))).toBe('b');
    editor.getEditorState().read(() => {
      const [before, checklist, after] = $getRoot().getChildren() as ListNode[];
      expect(before.getChildren().map((node) => $getId(node))).toEqual(['a']);
      expect(checklist.getListType()).toBe('check');
      expect(checklist.getTextContent()).toContain('Under second');
      expect(after.getListType()).toBe('number');
      expect(after.getStart()).toBe(3);
      expect(after.getChildren().map((node) => $getId(node))).toEqual(['c']);
    });
  });

  it("keeps a paragraph's properties on the task", () => {
    const tags = createState('tags', {
      parse: (value) => (Array.isArray(value) ? (value as string[]) : []),
    });
    const editor = editorWith(() => {
      const node = paragraph('para1', 'Call back')();
      $setState(node, tags, ['sales']);
      node.setFormat('center');
      return node;
    });

    convertBlockToTask(editor, keyOf(editor, 'para1'));
    const task = keyOf(editor, 'para1');
    expect(
      editor
        .getEditorState()
        .read(() => $getState($getNodeByKeyOrThrow(task), tags))
    ).toEqual(['sales']);
    expect(
      editor
        .getEditorState()
        .read(() => $getNodeByKeyOrThrow<ListItemNode>(task).getFormatType())
    ).toBe('center');
  });

  it('does not convert a read-only editor', () => {
    const editor = editorWith(paragraph('para1', 'Call back'));
    editor.setEditable(false);

    expect(convertBlockToTask(editor, keyOf(editor, 'para1'))).toBeUndefined();
    expect(lists(editor)).toEqual([['paragraph', 'para1:Call back']]);
  });

  it('leaves a task as it is', () => {
    const editor = editorWith(() =>
      $createListNode('check').append(item('todo', 'Do', true))
    );

    expect(convertBlockToTask(editor, keyOf(editor, 'todo'))).toBe('todo');
    expect(lists(editor)).toEqual([['check', ['todo:Do']]]);
  });
});
