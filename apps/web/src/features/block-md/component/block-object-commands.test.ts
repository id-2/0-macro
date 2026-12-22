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
  $getRoot,
  createEditor,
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

  it('leaves a task as it is', () => {
    const editor = editorWith(() =>
      $createListNode('check').append(item('todo', 'Do', true))
    );

    expect(convertBlockToTask(editor, keyOf(editor, 'todo'))).toBe('todo');
    expect(lists(editor)).toEqual([['check', ['todo:Do']]]);
  });
});
