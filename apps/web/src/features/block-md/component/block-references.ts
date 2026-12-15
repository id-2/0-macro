import {
  $writeBlockLink,
  readBlockLinks,
} from '@core/component/LexicalMarkdown/collaboration/workspace-state';
import { $getRoot } from 'lexical';
import {
  $readBlockOutline,
  $unambiguousRows,
  type OutlineBlock,
} from './block-outline';

export type BlockEdge = { source: string; target: string };
export type ReferenceChange =
  | { kind: 'link'; row: OutlineBlock; target: OutlineBlock }
  | { kind: 'unlink'; row: OutlineBlock; edge: BlockEdge };

function append(index: Map<string, string[]>, id: string, value: string) {
  const existing = index.get(id);
  if (existing) existing.push(value);
  else index.set(id, [value]);
}

// Only IDs are shared. Text, row numbers and inbound links are always derived
// from the current document, with no recursive expansion of cycles.
export function indexReferences(
  rows: readonly OutlineBlock[],
  links: readonly BlockEdge[]
) {
  const byId = new Map<string, OutlineBlock>();
  const order = new Map<string, number>();
  rows.forEach((row, index) => {
    if (!row.id) return;
    if (order.has(row.id)) byId.delete(row.id);
    else {
      order.set(row.id, index + 1);
      byId.set(row.id, row);
    }
  });
  const outgoing = new Map<string, string[]>();
  const incoming = new Map<string, string[]>();
  const edges: BlockEdge[] = [];
  for (const link of links) {
    const { source, target } = link;
    // Preserve the remaining endpoint's ability to remove a dangling link.
    if (byId.has(source)) append(outgoing, source, target);
    if (byId.has(target)) append(incoming, target, source);
    if (byId.has(source) && byId.has(target)) edges.push(link);
  }
  return { byId, order, incoming, outgoing, edges };
}

export type ReferenceGraph = ReturnType<typeof indexReferences>;

export function $readBlockReferences(rows: readonly OutlineBlock[]) {
  const links = readBlockLinks($getRoot().exportJSON().$ ?? {});
  return indexReferences($unambiguousRows(rows), links);
}

export function $changeReference(change: ReferenceChange) {
  const { row } = change;
  if (!row.id) return false;
  const graph = $readBlockReferences($readBlockOutline());
  if (graph.byId.get(row.id)?.key !== row.key) return false;
  if (change.kind === 'link') {
    const target = change.target;
    if (
      !target.id ||
      target.id === row.id ||
      graph.byId.get(target.id)?.key !== target.key
    )
      return false;
    if (graph.outgoing.get(row.id)?.includes(target.id)) return false;
    $writeBlockLink(row.id, target.id, true);
    return true;
  }
  const { source, target } = change.edge;
  if (
    (row.id === source && graph.outgoing.get(row.id)?.includes(target)) ||
    (row.id === target && graph.incoming.get(row.id)?.includes(source))
  ) {
    $writeBlockLink(source, target, false);
    return true;
  }
  return false;
}
