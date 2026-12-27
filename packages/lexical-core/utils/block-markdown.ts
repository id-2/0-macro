import { createHeadlessEditor } from '@lexical/headless';
import { $convertToMarkdownString } from '@lexical/markdown';
import {
  $isElementNode,
  $isRootNode,
  type LexicalNode,
  type SerializedEditorState,
  type SerializedLexicalNode,
} from 'lexical';
import { NodeReplacements, SupportedNodeTypes } from '../node-list';
import { EXTERNAL_TRANSFORMERS } from '../transformers';

function $serialize(node: LexicalNode): SerializedLexicalNode {
  const json = node.exportJSON();
  if (!$isElementNode(node)) return json;
  return {
    ...json,
    children: node.getChildren().map($serialize),
  } as SerializedLexicalNode;
}

/**
 * One block of a document, with its subtree, as external Markdown. A nested
 * block keeps its containers (a list item stays in its list) and nothing else
 * of the document.
 */
export function $blockAsMarkdown(node: LexicalNode): string {
  let json = $serialize(node);
  let parent = node.getParent();
  while (parent && !$isRootNode(parent)) {
    json = {
      ...parent.exportJSON(),
      children: [json],
    } as SerializedLexicalNode;
    parent = parent.getParent();
  }
  const state = {
    root: {
      type: 'root',
      version: 1,
      direction: null,
      format: '',
      indent: 0,
      children: [json],
    },
  } as unknown as SerializedEditorState;
  const editor = createHeadlessEditor({
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
    onError: (error) => {
      throw error;
    },
  });
  return editor
    .parseEditorState(state)
    .read(() => $convertToMarkdownString(EXTERNAL_TRANSFORMERS));
}
