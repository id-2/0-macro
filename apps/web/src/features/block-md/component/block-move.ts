import { loadMarkdownDocument } from '@app/features/block-md/queries/markdown-document';
import { $collectNestedGroup } from '@core/component/LexicalMarkdown/plugins/draggable-block/draggableBlockPlugin';
import { isStateEmpty } from '@core/component/LexicalMarkdown/utils';
import { holdPageForEdit } from '@core/util/reloadForNewerBuild';
import { $createListNode, $isListItemNode, $isListNode } from '@lexical/list';
import {
  fetchDiscussionsOn,
  type PlacedDiscussion,
  placeDiscussions,
} from '@queries/messages/marked-discussions';
import { LoroManager } from '@rox-one/collaboration/collab/manager';
import type {
  InitialSync,
  LiveSyncSource,
  SyncError,
} from '@rox-one/collaboration/collab/source';
import {
  $getId,
  $isCommentNode,
  $updateAllNodeIds,
  type NodeIdMappings,
  NodeReplacements,
  nodeIdPlugin,
  SupportedNodeTypes,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { type Span, Telemetry } from '@rox-one/observability';
import { storageServiceClient } from '@service-storage/client';
import {
  $getNodeByKey,
  $getRoot,
  $isElementNode,
  $isRootNode,
  $parseSerializedNode,
  createEditor,
  HISTORY_PUSH_TAG,
  type LexicalEditor,
  type LexicalNode,
  type NodeKey,
  type SerializedEditorState,
  type SerializedElementNode,
  type SerializedLexicalNode,
} from 'lexical';
import type { ResultAsync } from 'neverthrow';
import { BLOCK_MOVE_COMMAND } from './block-move-command';

/** A node with its children, ids and properties, as JSON. */
function $serialize(node: LexicalNode): SerializedLexicalNode {
  if (!$isElementNode(node)) return node.exportJSON();
  const json: SerializedElementNode = {
    ...node.exportJSON(),
    children: node.getChildren().map($serialize),
  };
  return json;
}

/** Ids of the saved comment marks in and under a node. */
function $commentMarkIds(node: LexicalNode): string[] {
  if (!$isElementNode(node)) return [];
  const own = $isCommentNode(node) && !node.getIsDraft() ? node.getIDs() : [];
  return [...own, ...node.getChildren().flatMap($commentMarkIds)];
}

/** Ids of a node and everything under it. */
function $ids(node: LexicalNode): string[] {
  const id = $getId(node);
  const children = $isElementNode(node) ? node.getChildren() : [];
  return [...(id ? [id] : []), ...children.flatMap($ids)];
}

/** The nodes a move takes: a top-level block, or a top-level list's item
 * with the items nested under it. */
function $movedNodes(node: LexicalNode) {
  if ($isRootNode(node.getParent())) return [node];
  const list = node.getParent();
  if (
    !$isListItemNode(node) ||
    !$isListNode(list) ||
    !$isRootNode(list.getParent())
  )
    return;
  return $collectNestedGroup(node);
}

/** Whether a block can move to another document: it has an id and is a
 * top-level block or an item of a top-level list. */
export function $canMoveToDocument(node: LexicalNode) {
  return !!$getId(node) && !!$movedNodes(node);
}

/** A block taken out of its document, and where it was. */
export type TakenBlock = {
  nodeId: string;
  /** One top-level node: list items travel in a list of their list's type. */
  block: SerializedLexicalNode;
  /** The top-level list the items came from, and the items around them. */
  listKey?: NodeKey;
  prevItemKey?: NodeKey;
  nextItemKey?: NodeKey;
  /** The top-level blocks around it. A list after it may merge into the
   * list before it, so its first item and settings are kept too. */
  prevKey?: NodeKey;
  nextKey?: NodeKey;
  nextFirstItemKey?: NodeKey;
  nextList?: SerializedElementNode;
};

function $rootNeighbours(node: LexicalNode) {
  const next = node.getNextSibling();
  return {
    prevKey: node.getPreviousSibling()?.getKey(),
    nextKey: next?.getKey(),
    ...($isListNode(next) && {
      nextFirstItemKey: next.getFirstChild()?.getKey(),
      nextList: { ...next.exportJSON(), children: [] },
    }),
  };
}

/** Take a block, with what is nested under it, out of the document. */
export function $takeBlock(key: NodeKey): TakenBlock | undefined {
  const node = $getNodeByKey(key);
  const nodeId = node && $getId(node);
  const nodes = node && $movedNodes(node);
  if (!node || !nodeId || !nodes) return;
  const parent = node.getParentOrThrow();
  let taken: TakenBlock;
  if ($isListItemNode(node)) {
    const { $: _state, ...wrapper } = parent.exportJSON();
    const block = {
      ...wrapper,
      children: nodes.map($serialize),
    } as SerializedLexicalNode;
    taken = {
      nodeId,
      block,
      listKey: parent.getKey(),
      prevItemKey: node.getPreviousSibling()?.getKey(),
      nextItemKey: nodes.at(-1)?.getNextSibling()?.getKey(),
      ...$rootNeighbours(parent),
    };
  } else {
    taken = { nodeId, block: $serialize(node), ...$rootNeighbours(node) };
  }
  // Last first: removing an item before its nesting wrappers would merge
  // them into the previous item's nested list.
  for (const each of nodes.toReversed()) each.remove();
  if ($isListNode(parent) && parent.isEmpty()) parent.remove();
  return taken;
}

function $attached(key: NodeKey | undefined) {
  const node = key ? $getNodeByKey(key) : null;
  return node?.isAttached() ? node : null;
}

/** Put a top-level node back between the blocks it was between. */
function $insertAtRoot(node: LexicalNode, taken: TakenBlock) {
  const next = $attached(taken.nextKey);
  if (next && $isRootNode(next.getParent())) return next.insertBefore(node);
  const item = $attached(taken.nextFirstItemKey);
  const list = item?.getParent();
  if (item && $isListNode(list) && $isRootNode(list.getParent())) {
    // The list after it merged into the one before: split it again, with
    // that list's own settings.
    if (!item.getPreviousSibling()) return list.insertBefore(node);
    const rest = taken.nextList
      ? $parseSerializedNode(taken.nextList)
      : $createListNode(list.getListType());
    if (!$isListNode(rest)) return list.insertAfter(node);
    rest.append(item, ...item.getNextSiblings());
    list.insertAfter(rest);
    return rest.insertBefore(node);
  }
  const prev = $attached(taken.prevKey);
  if (prev && $isRootNode(prev.getParent())) return prev.insertAfter(node);
  $getRoot().append(node);
}

/** Put a taken block back where it was, keeping its ids. */
export function $restoreBlock(taken: TakenBlock) {
  const list = $attached(taken.listKey);
  if ($isListNode(list)) {
    const items = (taken.block as SerializedElementNode).children.map(
      $parseSerializedNode
    );
    const next = $attached(taken.nextItemKey);
    const prev = $attached(taken.prevItemKey);
    if (next && next.getParent() === list) {
      for (const item of items) next.insertBefore(item);
    } else if ($isListItemNode(prev) && prev.getParent() === list) {
      let anchor: LexicalNode = $collectNestedGroup(prev).at(-1)!;
      for (const item of items) anchor = anchor.insertAfter(item);
    } else {
      list.append(...items);
    }
    return;
  }
  $insertAtRoot($parseSerializedNode(taken.block), taken);
}

/** Whether two runs of blocks hold the same ids and content; list numbering
 * depends on position and is ignored. */
function sameContent(a: LexicalNode[], b: LexicalNode[]) {
  const json = (nodes: LexicalNode[]) =>
    JSON.stringify(nodes.map($serialize), (key, value) =>
      key === 'value' ? undefined : value
    );
  return json(a) === json(b);
}

/** Ids of the list items in a block, in document order. */
function jsonItemIds(node: SerializedLexicalNode): string[] {
  const children = (node as Partial<SerializedElementNode>).children ?? [];
  return children.flatMap((child) => {
    const id = (child as { $?: { id?: unknown } }).$?.id;
    return [
      ...(child.type === 'listitem' && typeof id === 'string' ? [id] : []),
      ...jsonItemIds(child),
    ];
  });
}

function $itemIds(node: LexicalNode): string[] {
  if (!$isElementNode(node)) return [];
  return node.getChildren().flatMap((child) => {
    const id = $isListItemNode(child) ? $getId(child) : null;
    return [...(id ? [id] : []), ...$itemIds(child)];
  });
}

/** Where a block's ids landed in another document. */
export type PlacedBlock = {
  nodeId: string;
  /** Each list item's id in the block, to its id in the other document. */
  itemIds: Map<string, string>;
  /** Ids of the placed nodes, most of them the ones the block came with. */
  ids: Set<string>;
};

/** The id a block has where it landed. */
function placedId(id: string, movedId: string, placed: PlacedBlock) {
  const itemId = placed.itemIds.get(id);
  if (itemId) return itemId;
  if (placed.ids.has(id)) return id;
  return id === movedId ? placed.nodeId : undefined;
}

/**
 * Append a block to the end of another document as a separate peer and wait
 * until sync accepts it. The block keeps its ids unless that document already
 * holds them; a block an earlier, unacknowledged attempt already placed is
 * not placed again.
 */
export async function appendBlockToDocument(
  target: {
    source: LiveSyncSource;
    doInitialSync: () => ResultAsync<InitialSync, SyncError>;
  },
  block: SerializedLexicalNode
): Promise<PlacedBlock | undefined> {
  const { source } = target;
  const staged: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: source.documentId,
    ownsTelemetry: false,
  });
  const editor = createEditor({
    namespace: 'block-move',
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
    onError: (error) => {
      throw error;
    },
  });
  const mapping: NodeIdMappings = {
    idToNodeKeyMap: new Map(),
    nodeKeyToIdMap: new Map(),
  };
  const cleanup = nodeIdPlugin({
    nodes: SupportedNodeTypes,
    idLength: 8,
    mappings: mapping,
  })(editor);
  try {
    // Updates are only accepted once the connection's initial sync is in.
    const initial = await target.doInitialSync();
    if (initial.isErr()) return;
    const loaded = await staged.initializeFromSnapshot(initial.value.snapshot);
    if (loaded.isErr() || !staged.state) return;
    // A new document has no blocks, and may not have a root yet; the editor's
    // own empty root stands in for it.
    const state = staged.state.state as unknown as SerializedEditorState;
    if (!isStateEmpty(state))
      editor.setEditorState(editor.parseEditorState(state));
    const originalIds = jsonItemIds(block);
    let placed: NodeKey[] = [];
    let landed: PlacedBlock | undefined;
    editor.update(
      () => {
        $updateAllNodeIds(mapping);
        const node = $parseSerializedNode(block);
        const group = $isListNode(node) ? node.getChildren() : [node];
        const head = group[0];
        const headId = head && $getId(head);
        if (!headId) return;
        // An earlier attempt may have landed though its acknowledgement was
        // lost: the same blocks with the same ids and content are there.
        const existingKey = mapping.idToNodeKeyMap.get(headId);
        const existing = existingKey ? $getNodeByKey(existingKey) : null;
        if (existing?.isAttached()) {
          const there = $isListItemNode(existing)
            ? $collectNestedGroup(existing)
            : [existing];
          if (sameContent(there, group)) {
            landed = {
              nodeId: headId,
              itemIds: new Map(originalIds.map((id) => [id, id])),
              ids: new Set(there.flatMap($ids)),
            };
            return;
          }
        }
        $getRoot().append(node);
        placed = group.map((each) => each.getKey());
      },
      { discrete: true }
    );
    if (landed) return landed;
    // Keys of the moved nodes, not of their list: the list may merge into a
    // list it now follows.
    const ids = editor.getEditorState().read(() => {
      const nodes = placed.map((key) => $getNodeByKey(key));
      const nodeId = nodes[0] && $getId(nodes[0]);
      if (!nodeId || nodes.some((node) => !node?.isAttached())) return;
      const committed = nodes.flatMap((node) => {
        const id = $isListItemNode(node) ? $getId(node!) : null;
        return [...(id ? [id] : []), ...$itemIds(node!)];
      });
      if (committed.length !== originalIds.length) return;
      return {
        nodeId,
        itemIds: new Map(originalIds.map((id, i) => [id, committed[i]!])),
        ids: new Set(nodes.flatMap((node) => $ids(node!))),
      };
    });
    if (!ids) return;
    const version = staged.doc.oplogVersion();
    const synced = await staged.syncToLoro({
      ...editor.getEditorState().toJSON(),
    });
    if (synced.isErr()) return;
    const update = staged.doc.export({ mode: 'update', from: version });
    return (await source.pushUpdate([update])) ? ids : undefined;
  } finally {
    cleanup();
    staged.dispose();
  }
}

async function restoreThroughPeer(
  documentId: string,
  block: SerializedLexicalNode
) {
  const own = await loadMarkdownDocument(documentId).catch(() => undefined);
  if (!own) return false;
  try {
    const placed = await appendBlockToDocument(own, block).catch(
      () => undefined
    );
    return !!placed;
  } finally {
    own.source.cleanup();
  }
}

/** The text of a serialized block, one line per block inside it. */
function serializedText(node: SerializedLexicalNode): string {
  if ('text' in node && typeof node.text === 'string') return node.text;
  const children = (node as Partial<SerializedElementNode>).children ?? [];
  const inline = children.every((child) => !('children' in child));
  return children.map(serializedText).join(inline ? '' : '\n');
}

export type MoveOutcome =
  | 'moved'
  /** Moved, but a permanent link still points at this document. */
  | 'link-failed'
  /** Moved, but a discussion on it is still in this document. */
  | 'discussion-failed'
  | 'missing'
  | 'readonly'
  | 'failed'
  /** Failed, and the block could not be put back: here is its text. */
  | { lost: string };

type MoveOptions = {
  editor: LexicalEditor;
  documentId: string;
  key: NodeKey;
  toDocumentId: string;
};

/**
 * Move a block, with what is nested under it, to the end of another markdown
 * document, keeping its ids, properties and objects. The block leaves this
 * document in the same step that copies it, so nothing typed meanwhile is
 * lost, and comes back if the other document does not accept it. Its
 * permanent links and the discussions on it and on its text follow it.
 */
export function moveBlockToDocument(
  options: MoveOptions
): Promise<MoveOutcome> {
  return Telemetry.span('document.block.move', async (span) => {
    span.setAttr('document.id', options.documentId);
    span.setAttr('document.target_id', options.toDocumentId);
    const outcome = await moveBlock(options, span);
    span.setAttr(
      'move.outcome',
      typeof outcome === 'string' ? outcome : 'lost'
    );
    return outcome;
  });
}

async function moveBlock(
  options: MoveOptions,
  span: Span
): Promise<MoveOutcome> {
  const { editor, documentId, key, toDocumentId } = options;
  const movable = editor.getEditorState().read(() => {
    const node = $getNodeByKey(key);
    return !!node && $canMoveToDocument(node);
  });
  if (!movable) return 'missing';
  let target: Awaited<ReturnType<typeof loadMarkdownDocument>>;
  try {
    target = await loadMarkdownDocument(toDocumentId, span);
  } catch {
    return 'failed';
  }
  let releasePage: (() => void) | undefined;
  try {
    if (!target.permissions.canEdit) return 'readonly';
    // Before the block leaves: that detaches its discussions from their marks.
    const commented = editor.getEditorState().read(() => {
      const node = $getNodeByKey(key);
      const nodes = (node && $movedNodes(node)) ?? [];
      return {
        markIds: new Set(nodes.flatMap($commentMarkIds)),
        blockIds: new Set(nodes.flatMap($ids)),
      };
    });
    let discussions: PlacedDiscussion[];
    try {
      discussions = await fetchDiscussionsOn(documentId, commented, span);
      span.setAttr('move.discussions', discussions.length);
    } catch {
      return 'failed';
    }
    // From here the block may be in neither document until the move settles.
    releasePage = holdPageForEdit();
    editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'started');
    let taken: TakenBlock | undefined;
    editor.update(
      () => {
        taken = $takeBlock(key);
        // A discussion that also marks text outside the block stays here.
        const left = new Set($commentMarkIds($getRoot()));
        discussions = discussions.filter(
          ({ place }) => 'blockId' in place || !left.has(place.markId)
        );
      },
      { discrete: true, tag: HISTORY_PUSH_TAG }
    );
    const moved = taken;
    if (!moved) return 'missing';
    const placed = await appendBlockToDocument(target, moved.block).catch(
      () => undefined
    );
    if (!placed) {
      if (editor.getRootElement()?.isConnected) {
        editor.update(() => $restoreBlock(moved), {
          discrete: true,
          tag: HISTORY_PUSH_TAG,
        });
      } else if (!(await restoreThroughPeer(documentId, moved.block))) {
        // The document was closed meanwhile and could not take the block
        // back as a peer either.
        return { lost: serializedText(moved.block) };
      }
      // Losing its text detaches a discussion; one on a block only waits.
      const detached = discussions.filter(({ place }) => 'markId' in place);
      await placeDiscussions(detached, documentId, documentId, span);
      return 'failed';
    }
    const pairs = new Map(placed.itemIds).set(moved.nodeId, placed.nodeId);
    const landed = discussions.flatMap<PlacedDiscussion>(
      ({ rootId, place }) => {
        if ('markId' in place) return [{ rootId, place }];
        const blockId = placedId(place.blockId, moved.nodeId, placed);
        return blockId ? [{ rootId, place: { blockId } }] : [];
      }
    );
    const [discussionsMoved, results] = await Promise.all([
      placeDiscussions(landed, documentId, toDocumentId, span),
      Promise.all(
        [...pairs].map(async ([nodeId, toNodeId]) => {
          const moveLink = () =>
            span.run(() =>
              storageServiceClient.moveDocumentObject({
                documentId,
                nodeId,
                toDocumentId,
                toNodeId,
              })
            );
          // Repeating a move is safe, and its answer may have been lost.
          const result = await moveLink();
          return result.isOk() ? result : moveLink();
        })
      ),
    ]);
    if (!discussionsMoved || landed.length < discussions.length)
      return 'discussion-failed';
    return results.every((result) => result.isOk()) ? 'moved' : 'link-failed';
  } finally {
    if (releasePage) editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');
    releasePage?.();
    target.source.cleanup();
  }
}
