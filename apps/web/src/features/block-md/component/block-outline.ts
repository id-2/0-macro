import { $isListItemNode, $isListNode, type ListNode } from '@lexical/list';
import { $isHeadingNode } from '@lexical/rich-text';
import { $dfsIterator } from '@lexical/utils';
import { $getId } from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $getNodeByKey,
  $getRoot,
  $isParagraphNode,
  type LexicalNode,
  type NodeKey,
} from 'lexical';

export type OutlineBlock = {
  key: NodeKey;
  id: string | null;
  depth: number;
  text: string;
  searchText?: string;
  heading: boolean;
  hasChildren: boolean;
};

const PREVIEW_LENGTH = 160;

export function $readBlockOutline(): OutlineBlock[] {
  const rows: OutlineBlock[] = [];
  const sections: number[] = [];

  function append(
    node: LexicalNode,
    depth: number,
    content = node.getTextContent()
  ) {
    const text = content.trim().replace(/\s+/g, ' ');
    if (!text && $isParagraphNode(node)) return;

    const previous = rows.at(-1);
    if (previous && previous.depth < depth) previous.hasChildren = true;
    rows.push({
      key: node.getKey(),
      id: $getId(node),
      depth,
      ...(text.length > PREVIEW_LENGTH ? { searchText: text } : {}),
      text:
        text.length > PREVIEW_LENGTH
          ? `${text.slice(0, PREVIEW_LENGTH)}…`
          : text,
      heading: $isHeadingNode(node),
      hasChildren: false,
    });
  }

  function appendList(list: ListNode, depth: number) {
    // Lexical wraps a nested list in its own list item after the parent.
    // The wrapper has no content of its own. An indented first item may
    // have no preceding sibling to act as a parent.
    let hasParent = false;
    for (const item of list.getChildren()) {
      if (!$isListItemNode(item)) continue;
      const children = item.getChildren();
      const lists = children.filter($isListNode);
      if (!lists.length) {
        append(item, depth);
        hasParent = true;
        continue;
      }
      // Some imports put a list directly after the parent's inline content.
      if (lists.length !== children.length) {
        const label = children
          .filter((child) => !$isListNode(child))
          .map((child) => child.getTextContent())
          .join('');
        append(item, depth, label);
        hasParent = true;
      }
      for (const nested of lists) {
        appendList(nested, hasParent ? depth + 1 : depth);
      }
    }
  }

  for (const node of $getRoot().getChildren()) {
    if ($isHeadingNode(node)) {
      const level = Number(node.getTag().slice(1));
      while (sections.length && sections[sections.length - 1] >= level) {
        sections.pop();
      }
      append(node, sections.length);
      sections.push(level);
    } else if ($isListNode(node)) {
      appendList(node, sections.length);
    } else {
      // Keep code, tables and embeds atomic, including their internal text.
      append(node, sections.length);
    }
  }
  return rows;
}

export function visibleOutlineBlocks(
  rows: readonly OutlineBlock[],
  focusKey: NodeKey | undefined,
  collapsed: ReadonlySet<NodeKey>
): OutlineBlock[] {
  const start = focusKey ? rows.findIndex((row) => row.key === focusKey) : -1;
  const result: OutlineBlock[] = [];
  let hiddenBelow = Infinity;
  for (let i = Math.max(0, start); i < rows.length; i++) {
    const row = rows[i];
    if (start >= 0 && i > start && row.depth <= rows[start].depth) break;
    if (row.depth > hiddenBelow) continue;
    hiddenBelow = collapsed.has(row.key) ? row.depth : Infinity;
    result.push(row);
  }
  return result;
}

// Never substitute a different paragraph with a matching label after a
// concurrent replacement. Keys are local to this mounted editor only.
export function $isOutlineTarget(row: OutlineBlock) {
  const node = $getNodeByKey(row.key);
  return !!node?.isAttached() && $getId(node) === row.id;
}

export function $unambiguousRows(rows: readonly OutlineBlock[]) {
  // A colliding ID may also belong to an inline span or empty paragraph
  // omitted from the outline. Avoid routing to an ambiguous destination.
  const seen = new Set<string>();
  const duplicates = new Set<string>();
  for (const { node } of $dfsIterator()) {
    const id = $getId(node);
    if (!id) continue;
    if (seen.has(id)) duplicates.add(id);
    seen.add(id);
  }
  if (!duplicates.size) return rows;
  return rows.map((row) =>
    row.id && duplicates.has(row.id) ? { ...row, id: null } : row
  );
}
