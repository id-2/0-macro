import { $collectNestedGroup } from '@core/component/LexicalMarkdown/plugins/draggable-block/draggableBlockPlugin';
import {
  $canIndentListItem,
  $canOutdentListItem,
  $indentListItem,
  $outdentListItem,
} from '@core/component/LexicalMarkdown/plugins/list-swipe-indent/listSwipeIndentPlugin';
import { buildSimpleEntityUrl } from '@core/util/url';
import {
  $createListItemNode,
  $isListItemNode,
  $isListNode,
  type ListItemNode,
} from '@lexical/list';
import {
  $isHeadingNode,
  $isQuoteNode,
  type HeadingNode,
} from '@lexical/rich-text';
import { $isTableNode } from '@lexical/table';
import { $dfsIterator } from '@lexical/utils';
import { $getId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import type { DocumentObjectKind } from '@service-storage/client';
import {
  $createParagraphNode,
  $createTextNode,
  $getNodeByKey,
  $getRoot,
  $isParagraphNode,
  $isTextNode,
  HISTORY_PUSH_TAG,
  type LexicalEditor,
  type LexicalNode,
  SKIP_DOM_SELECTION_TAG,
  SKIP_SCROLL_INTO_VIEW_TAG,
} from 'lexical';
import { URL_PARAMS } from '../constants';
import { $isOutlineTarget, type OutlineBlock } from './block-outline';

export type OutlineMove = 'up' | 'down' | 'indent' | 'outdent';
type Change =
  | { type: 'first'; text: string }
  | { type: 'insert'; row: OutlineBlock; text: string }
  | { type: 'edit'; row: OutlineBlock; before: string; text: string }
  | { type: 'move'; row: OutlineBlock; direction: OutlineMove };

/** The row's node when its id names only that block, so a link to the id
 * still finds it after reload. */
export function $uniqueTarget(row: OutlineBlock) {
  if (!row.id || !$isOutlineTarget(row)) return;
  for (const { node } of $dfsIterator()) {
    if ($getId(node) === row.id && node.getKey() !== row.key) return;
  }
  return $getNodeByKey(row.key) ?? undefined;
}

export function $blockObjectKind(
  node: LexicalNode
): DocumentObjectKind | undefined {
  if ($isHeadingNode(node)) return 'heading';
  if ($isListItemNode(node))
    return node.getChecked() === undefined ? 'list_item' : 'task';
  if ($isParagraphNode(node)) return 'paragraph';
  if ($isQuoteNode(node)) return 'quote';
  if ($isTableNode(node)) return 'table';
  return undefined;
}

/** The block a permanent link can name: its id and object kind. */
export function $outlineObject(row: OutlineBlock) {
  const node = $uniqueTarget(row);
  const kind = node && $blockObjectKind(node);
  if (!node || !kind || !row.id) return;
  return { nodeId: row.id, kind };
}

export function $outlineLink(row: OutlineBlock, documentId: string) {
  if (!row.id || !documentId || !$uniqueTarget(row)) return;
  return buildSimpleEntityUrl(
    { type: 'md', id: documentId },
    { [URL_PARAMS.nodeId]: row.id }
  );
}

// A plain input can safely round-trip a single text run, including its
// formatting. Never flatten inline links, marks, embeds or a split run.
function $label(node: LexicalNode) {
  if (
    !$isParagraphNode(node) &&
    !$isHeadingNode(node) &&
    !$isListItemNode(node)
  )
    return;
  const content = node.getChildren().filter((child) => !$isListNode(child));
  if (content.length === 0) return { text: '', leaf: null };
  const leaf = content[0];
  if (content.length !== 1 || !$isTextNode(leaf) || !leaf.isSimpleText())
    return;
  const text = leaf.getTextContent();
  if (!/[\n\r]/.test(text)) return { text, leaf };
}

// A heading owns all following blocks up to the next heading at or above
// its level. Only exchange complete sections with same-rank siblings.
function $section(heading: HeadingNode) {
  const blocks: LexicalNode[] = [heading];
  let next = heading.getNextSibling();
  while (next && (!$isHeadingNode(next) || next.getTag() > heading.getTag())) {
    blocks.push(next);
    next = next.getNextSibling();
  }
  return blocks;
}

function $headingPair(node: HeadingNode, up: boolean) {
  const group = $section(node);
  let peer = up
    ? node.getPreviousSibling()
    : group[group.length - 1].getNextSibling();
  while (
    up &&
    peer &&
    (!$isHeadingNode(peer) || peer.getTag() > node.getTag())
  ) {
    peer = peer.getPreviousSibling();
  }
  if ($isHeadingNode(peer) && peer.getTag() === node.getTag()) {
    return up
      ? { before: peer, group }
      : { before: node, group: $section(peer) };
  }
}

function $itemPair(node: ListItemNode, up: boolean) {
  const group = $collectNestedGroup(node);
  let peer = up
    ? node.getPreviousSibling()
    : group[group.length - 1].getNextSibling();
  while (
    up &&
    $isListItemNode(peer) &&
    peer.getChildrenSize() &&
    peer.getChildren().every($isListNode)
  ) {
    peer = peer.getPreviousSibling();
  }
  if ($isListItemNode(peer) && peer.getIndent() === node.getIndent()) {
    return up
      ? { before: peer, group }
      : { before: node, group: $collectNestedGroup(peer) };
  }
}

function $movePair(node: LexicalNode, up: boolean) {
  if ($isHeadingNode(node)) return $headingPair(node, up);
  if ($isListItemNode(node)) return $itemPair(node, up);
  if ($isParagraphNode(node)) {
    const peer = up ? node.getPreviousSibling() : node.getNextSibling();
    if ($isParagraphNode(peer)) {
      return up
        ? { before: peer, group: [node] }
        : { before: node, group: [peer] };
    }
  }
}

export function $outlineOptions(row: OutlineBlock) {
  if (!$isOutlineTarget(row)) return;
  const node = $getNodeByKey(row.key);
  if (!node) return;
  const list = $isListItemNode(node);
  return {
    text: $label(node)?.text,
    insert: list || $isHeadingNode(node) || $isParagraphNode(node),
    up: !!$movePair(node, true),
    down: !!$movePair(node, false),
    indent: list && $canIndentListItem(node),
    outdent: list && $canOutdentListItem(node),
  };
}

function $applyChange(change: Change) {
  if (
    change.type !== 'move' &&
    (!change.text.trim() || /[\r\n]/.test(change.text))
  )
    return false;
  if (change.type === 'first') {
    const root = $getRoot();
    if (
      root
        .getChildren()
        .some(
          (node) =>
            !$isParagraphNode(node) ||
            node
              .getChildren()
              .some(
                (child) =>
                  !$isTextNode(child) ||
                  !child.isSimpleText() ||
                  child.getTextContent().trim() !== ''
              )
        )
    )
      return false;
    const first = root.getFirstChild();
    const paragraph = $isParagraphNode(first) ? first : $createParagraphNode();
    if (!first) root.append(paragraph);
    paragraph.clear();
    paragraph.append($createTextNode(change.text));
    return true;
  }

  if (!$isOutlineTarget(change.row)) return false;
  const node = $getNodeByKey(change.row.key);
  if (
    !$isListItemNode(node) &&
    !$isHeadingNode(node) &&
    !$isParagraphNode(node)
  )
    return false;
  if (change.type === 'edit') {
    const label = $label(node);
    if (!label || label.text !== change.before) return false;
    if (label.leaf) label.leaf.setTextContent(change.text);
    else node.splice(0, 0, [$createTextNode(change.text)]);
    return true;
  }
  if (change.type === 'insert') {
    const next = $isListItemNode(node)
      ? $createListItemNode()
      : $createParagraphNode();
    const group = $isListItemNode(node) ? $collectNestedGroup(node) : [node];
    group[group.length - 1].insertAfter(
      next.append($createTextNode(change.text))
    );
    return true;
  }
  return $move(node, change.direction);
}

function $move(node: LexicalNode, direction: OutlineMove) {
  if (direction === 'indent')
    return $isListItemNode(node) && $indentListItem(node);
  if (direction === 'outdent')
    return $isListItemNode(node) && $outdentListItem(node);
  const swap = $movePair(node, direction === 'up');
  if (!swap) return false;
  for (const block of swap.group) swap.before.insertBefore(block);
  return true;
}

/** Re-read permissions and target identity inside the same editor update as the write. */
export function applyOutlineChange(
  editor: LexicalEditor,
  canEdit: () => boolean,
  change: Change
) {
  let applied = false;
  editor.update(
    () => {
      if (
        !canEdit() ||
        !editor.isEditable() ||
        editor.getRootElement()?.getAttribute('aria-readonly') === 'true'
      )
        return;
      applied = $applyChange(change);
    },
    {
      discrete: true,
      tag: [
        HISTORY_PUSH_TAG,
        SKIP_DOM_SELECTION_TAG,
        SKIP_SCROLL_INTO_VIEW_TAG,
      ],
    }
  );
  return applied;
}
