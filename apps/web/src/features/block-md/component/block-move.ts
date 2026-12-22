import { loadMarkdownDocument } from '@app/features/block-md/queries/markdown-document';
import { $collectNestedGroup } from '@core/component/LexicalMarkdown/plugins/draggable-block/draggableBlockPlugin';
import { isStateEmpty } from '@core/component/LexicalMarkdown/utils';
import { $isListItemNode, $isListNode } from '@lexical/list';
import { LoroManager } from '@rox-one/collaboration/collab/manager';
import type {
  InitialSync,
  LiveSyncSource,
  SyncError,
} from '@rox-one/collaboration/collab/source';
import {
  $getId,
  $updateAllNodeIds,
  type NodeIdMappings,
  NodeReplacements,
  nodeIdPlugin,
  SupportedNodeTypes,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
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

/** A node with its children, ids and properties, as JSON. */
function $serialize(node: LexicalNode): SerializedLexicalNode {
  if (!$isElementNode(node)) return node.exportJSON();
  const json: SerializedElementNode = {
    ...node.exportJSON(),
    children: node.getChildren().map($serialize),
  };
  return json;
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
  /** The top-level list the items came from. */
  listKey?: NodeKey;
  index: number;
  rootIndex: number;
};

/** Take a block, with what is nested under it, out of the document. */
export function $takeBlock(key: NodeKey): TakenBlock | undefined {
  const node = $getNodeByKey(key);
  const nodeId = node && $getId(node);
  const nodes = node && $movedNodes(node);
  if (!node || !nodeId || !nodes) return;
  const parent = node.getParentOrThrow();
  const index = node.getIndexWithinParent();
  let taken: TakenBlock;
  if ($isListItemNode(node)) {
    const { $: _state, ...wrapper } = parent.exportJSON();
    const block = {
      ...wrapper,
      children: nodes.map($serialize),
    } as SerializedLexicalNode;
    const rootIndex = parent.getIndexWithinParent();
    taken = { nodeId, block, listKey: parent.getKey(), index, rootIndex };
  } else {
    taken = { nodeId, block: $serialize(node), index, rootIndex: index };
  }
  for (const each of nodes) each.remove();
  if ($isListNode(parent) && parent.isEmpty()) parent.remove();
  return taken;
}

/** Put a taken block back where it was, keeping its ids. */
export function $restoreBlock(taken: TakenBlock) {
  const list = taken.listKey ? $getNodeByKey(taken.listKey) : null;
  if ($isListNode(list) && list.isAttached()) {
    const items = (taken.block as SerializedElementNode).children.map(
      $parseSerializedNode
    );
    const anchor = list.getChildAtIndex(taken.index);
    if (anchor) for (const item of items) anchor.insertBefore(item);
    else list.append(...items);
    return;
  }
  const node = $parseSerializedNode(taken.block);
  const anchor = $getRoot().getChildAtIndex(taken.rootIndex);
  if (anchor) anchor.insertBefore(node);
  else $getRoot().append(node);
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
};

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
    let placed: NodeKey | undefined;
    let landed: PlacedBlock | undefined;
    editor.update(
      () => {
        $updateAllNodeIds(mapping);
        const node = $parseSerializedNode(block);
        const head = $isListNode(node) ? node.getFirstChild() : node;
        if (!head) return;
        const headId = $getId(head);
        const existingKey = headId
          ? mapping.idToNodeKeyMap.get(headId)
          : undefined;
        const existing = existingKey ? $getNodeByKey(existingKey) : null;
        if (
          headId &&
          existing?.isAttached() &&
          existing.getType() === head.getType() &&
          existing.getTextContent() === head.getTextContent()
        ) {
          landed = {
            nodeId: headId,
            itemIds: new Map(originalIds.map((id) => [id, id])),
          };
          return;
        }
        $getRoot().append(node);
        placed = node.getKey();
      },
      { discrete: true }
    );
    if (landed) return landed;
    const key = placed;
    const ids =
      key &&
      editor.getEditorState().read(() => {
        const node = $getNodeByKey(key);
        const head = $isListNode(node) ? node.getFirstChild() : node;
        const nodeId = head && $getId(head);
        if (!node || !nodeId) return;
        const committed = $itemIds(node);
        if (committed.length !== originalIds.length) return;
        return {
          nodeId,
          itemIds: new Map(originalIds.map((id, i) => [id, committed[i]!])),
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

export type MoveOutcome =
  | 'moved'
  /** Moved, but a permanent link still points at this document. */
  | 'link-failed'
  | 'missing'
  | 'readonly'
  | 'failed';

/**
 * Move a block, with what is nested under it, to the end of another markdown
 * document, keeping its ids, properties and objects. The block leaves this
 * document in the same step that copies it, so nothing typed meanwhile is
 * lost, and comes back if the other document does not accept it. Its
 * permanent links follow it.
 */
export async function moveBlockToDocument(options: {
  editor: LexicalEditor;
  documentId: string;
  key: NodeKey;
  toDocumentId: string;
}): Promise<MoveOutcome> {
  const { editor, documentId, key, toDocumentId } = options;
  const movable = editor.getEditorState().read(() => {
    const node = $getNodeByKey(key);
    return !!node && $canMoveToDocument(node);
  });
  if (!movable) return 'missing';
  let target: Awaited<ReturnType<typeof loadMarkdownDocument>>;
  try {
    target = await loadMarkdownDocument(toDocumentId);
  } catch {
    return 'failed';
  }
  try {
    if (!target.permissions.canEdit) return 'readonly';
    let taken: TakenBlock | undefined;
    editor.update(
      () => {
        taken = $takeBlock(key);
      },
      { discrete: true, tag: HISTORY_PUSH_TAG }
    );
    const moved = taken;
    if (!moved) return 'missing';
    const placed = await appendBlockToDocument(target, moved.block).catch(
      () => undefined
    );
    if (!placed) {
      editor.update(() => $restoreBlock(moved), {
        discrete: true,
        tag: HISTORY_PUSH_TAG,
      });
      return 'failed';
    }
    const pairs = new Map(placed.itemIds).set(moved.nodeId, placed.nodeId);
    const results = await Promise.all(
      [...pairs].map(([nodeId, toNodeId]) =>
        storageServiceClient.moveDocumentObject({
          documentId,
          nodeId,
          toDocumentId,
          toNodeId,
        })
      )
    );
    return results.every((result) => result.isOk()) ? 'moved' : 'link-failed';
  } finally {
    target.source.cleanup();
  }
}
