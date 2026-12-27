import { $isListItemNode, $isListNode } from '@lexical/list';
import { $isHeadingNode, $isQuoteNode } from '@lexical/rich-text';
import { $isTableNode } from '@lexical/table';
import {
  $isImageNode,
  $isSyncedBlockNode,
  $isVideoNode,
} from '@rox-one/lexical-core';
import { $getId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import type { DocumentObjectKind } from '@service-storage/client';
import { $getRoot, $isParagraphNode, type LexicalNode } from 'lexical';

/** A block of a document that can be embedded elsewhere. */
export type PickableBlock = {
  nodeId: string;
  kind: DocumentObjectKind;
  text: string;
};

function $kindOf(node: LexicalNode): DocumentObjectKind | undefined {
  if ($isHeadingNode(node)) return 'heading';
  if ($isQuoteNode(node)) return 'quote';
  if ($isTableNode(node)) return 'table';
  if ($isImageNode(node) || $isVideoNode(node)) return 'file';
  if ($isListItemNode(node)) {
    return node.getChecked() === undefined ? 'list_item' : 'task';
  }
  if ($isParagraphNode(node)) return 'paragraph';
  return undefined;
}

/**
 * The blocks of the active document a person can embed, in reading order:
 * top-level blocks and the items of top-level lists. Empty paragraphs and
 * other synced blocks are left out; `query` keeps those whose text contains it.
 */
export function $pickableBlocks(query = ''): PickableBlock[] {
  const needle = query.trim().toLocaleLowerCase();
  const blocks: PickableBlock[] = [];
  const visit = (node: LexicalNode) => {
    if ($isSyncedBlockNode(node)) return;
    if ($isListNode(node)) {
      for (const item of node.getChildren()) {
        const nested =
          $isListItemNode(item) && $isListNode(item.getFirstChild());
        if (!nested) visit(item);
      }
      return;
    }
    const nodeId = $getId(node);
    const kind = $kindOf(node);
    const text = node.getTextContent().trim();
    if (!nodeId || !kind || (kind === 'paragraph' && !text)) return;
    if (needle && !text.toLocaleLowerCase().includes(needle)) return;
    blocks.push({ nodeId, kind, text });
  };
  for (const child of $getRoot().getChildren()) visit(child);
  return blocks;
}
