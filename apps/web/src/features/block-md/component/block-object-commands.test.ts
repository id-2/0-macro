import { nodeTransformPlugin } from '@core/component/LexicalMarkdown/plugins/node-transform/nodeTransformPlugin';
import {
  $createListItemNode,
  $createListNode,
  $insertList,
  INSERT_CHECK_LIST_COMMAND,
  ListItemNode,
  ListNode,
} from '@lexical/list';
import { $getId, $setId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  COMMAND_PRIORITY_LOW,
  createEditor,
  type LexicalNode,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import { convertSelectedBlockToTask } from './block-object-commands';

function editorWith(block: () => LexicalNode) {
  const editor = createEditor({ nodes: [ListNode, ListItemNode] });
  nodeTransformPlugin()(editor);
  editor.registerCommand(
    INSERT_CHECK_LIST_COMMAND,
    () => {
      $insertList('check');
      return true;
    },
    COMMAND_PRIORITY_LOW
  );
  editor.update(
    () => {
      const node = block();
      $getRoot().append(node);
      node.selectStart();
    },
    { discrete: true }
  );
  return editor;
}

describe('convertSelectedBlockToTask', () => {
  it('turns a paragraph into a task that keeps its block id', () => {
    const editor = editorWith(() => {
      const paragraph = $createParagraphNode().append(
        $createTextNode('Call back')
      );
      $setId(paragraph, 'para1');
      return paragraph;
    });

    expect(convertSelectedBlockToTask(editor)).toEqual({
      nodeId: 'para1',
      kind: 'task',
    });
    editor.getEditorState().read(() => {
      const list = $getRoot().getFirstChildOrThrow<ListNode>();
      expect(list.getListType()).toBe('check');
      const item = list.getFirstChildOrThrow<ListItemNode>();
      expect($getId(item)).toBe('para1');
      expect(item.getTextContent()).toBe('Call back');
    });
  });

  it('leaves a task as it is', () => {
    const editor = editorWith(() => {
      const item = $createListItemNode(false).append($createTextNode('Do'));
      $setId(item, 'todo');
      return $createListNode('check').append(item);
    });
    editor.update(
      () =>
        $getRoot()
          .getFirstChildOrThrow<ListNode>()
          .getFirstChildOrThrow<ListItemNode>()
          .selectStart(),
      { discrete: true }
    );

    expect(convertSelectedBlockToTask(editor)).toEqual({
      nodeId: 'todo',
      kind: 'task',
    });
    editor.getEditorState().read(() => {
      expect($getRoot().getFirstChildOrThrow<ListNode>().getListType()).toBe(
        'check'
      );
    });
  });
});
