/**
 * Replacing the text a comment mark covers, for a suggested edit a person
 * accepted. Nothing is model-driven: the text changes only while it still reads
 * as it did when the edit was suggested, so an accepted edit never overwrites
 * what someone else wrote there since.
 */

import { $dfs } from '@lexical/utils';
import { $isCommentNode } from '@rox-one/lexical-core';
import {
  $getRoot,
  $isElementNode,
  $isLineBreakNode,
  $isTabNode,
  $isTextNode,
  type LexicalNode,
  type TextNode,
} from 'lexical';

/** Why the text was left alone. */
export type ReplaceRefusal =
  | 'missing'
  | 'spans_blocks'
  | 'changed'
  | 'not_plain';

export type ReplaceResult =
  | { ok: true; previousText: string; changed: boolean }
  | { ok: false; reason: ReplaceRefusal; message: string };

type Leaf = { node: LexicalNode; start: number; end: number };

const MESSAGES: Record<ReplaceRefusal, string> = {
  missing: 'The text this discussion was on is no longer in the document.',
  spans_blocks:
    'The discussion covers more than one paragraph, heading, list item or table cell. An edit can be suggested for text within one of them.',
  changed: 'The text has changed since this edit was suggested.',
  not_plain:
    'The edit would change a mention, a tab or another embedded item, not only text.',
};

function refuse(reason: ReplaceRefusal): ReplaceResult {
  return { ok: false, reason, message: MESSAGES[reason] };
}

function $isMarked(node: LexicalNode, markId: string): boolean {
  return node
    .getParents()
    .some(
      (parent) => $isCommentNode(parent) && parent.getIDs().includes(markId)
    );
}

/** What the mark covers, in document order. Overlapping comments split a mark
 * into nested or neighbouring nodes, so leaves are collected and not marks. */
function $markedLeaves(markId: string): Leaf[] {
  const leaves: Leaf[] = [];
  let offset = 0;
  for (const { node } of $dfs($getRoot())) {
    if ($isElementNode(node) || !$isMarked(node, markId)) continue;
    const length = $isLineBreakNode(node) ? 1 : node.getTextContentSize();
    leaves.push({ node, start: offset, end: offset + length });
    offset += length;
  }
  return leaves;
}

function $blockKey(node: LexicalNode): string | undefined {
  return node
    .getParents()
    .find((parent) => $isElementNode(parent) && !parent.isInline())
    ?.getKey();
}

const isHighSurrogate = (unit: number) => unit >= 0xd800 && unit <= 0xdbff;
const isLowSurrogate = (unit: number) => unit >= 0xdc00 && unit <= 0xdfff;

/** The one range where the texts differ, never cutting a character in half. */
function difference(before: string, after: string) {
  const shorter = Math.min(before.length, after.length);
  let start = 0;
  while (start < shorter && before[start] === after[start]) start++;
  if (start > 0 && isHighSurrogate(before.charCodeAt(start - 1))) start--;
  let tail = 0;
  while (
    tail < shorter - start &&
    before[before.length - 1 - tail] === after[after.length - 1 - tail]
  )
    tail++;
  if (tail > 0 && isLowSurrogate(before.charCodeAt(before.length - tail)))
    tail--;
  return {
    start,
    end: before.length - tail,
    insert: after.slice(start, after.length - tail),
  };
}

// A tab is a text node that refuses to be spliced.
const isPlainText = (leaf: Leaf): leaf is Leaf & { node: TextNode } =>
  $isTextNode(leaf.node) &&
  !$isTabNode(leaf.node) &&
  !leaf.node.isToken() &&
  !leaf.node.isSegmented();

/**
 * Make the text under comment mark `markId` read `text`, changing only the part
 * that differs, so the formatting around it and the mark itself stay. With
 * `expected`, refuses once the text reads differently; text that already reads
 * `text` is a repeat of an applied edit and succeeds. `dryRun` answers without
 * changing anything. Must run inside an editor update.
 */
export function $replaceMarkedText(
  markId: string,
  text: string,
  { expected, dryRun = false }: { expected?: string; dryRun?: boolean } = {}
): ReplaceResult {
  const leaves = $markedLeaves(markId);
  if (!leaves.length) return refuse('missing');
  if (new Set(leaves.map(({ node }) => $blockKey(node))).size > 1)
    return refuse('spans_blocks');

  const current = leaves
    .map(({ node }) => ($isLineBreakNode(node) ? '\n' : node.getTextContent()))
    .join('');
  if (current === text)
    return { ok: true, previousText: current, changed: false };
  if (expected !== undefined && current !== expected) return refuse('changed');

  const { start, end, insert } = difference(current, text);
  const touched = leaves.filter((leaf) => leaf.start < end && leaf.end > start);
  if (
    touched.some((leaf) => !isPlainText(leaf) && !$isLineBreakNode(leaf.node))
  )
    return refuse('not_plain');
  const plain = leaves.filter(isPlainText);
  // New text takes the formatting of what it replaces, else of the text before
  // it, else of the text after.
  const target =
    plain.find((leaf) => touched.includes(leaf)) ??
    plain.find((leaf) => leaf.start < start && leaf.end === start) ??
    plain.find((leaf) => leaf.start === end);
  if (insert && !target) return refuse('not_plain');
  if (dryRun) return { ok: true, previousText: current, changed: true };

  if (insert && target && !touched.includes(target))
    target.node.spliceText(start - target.start, 0, insert);
  for (const leaf of touched) {
    if (!isPlainText(leaf)) {
      leaf.node.remove();
      continue;
    }
    const from = Math.max(start, leaf.start) - leaf.start;
    const to = Math.min(end, leaf.end) - leaf.start;
    const next = leaf.node.spliceText(
      from,
      to - from,
      leaf === target ? insert : ''
    );
    if (next.getTextContentSize() === 0) next.remove();
  }
  return { ok: true, previousText: current, changed: true };
}
