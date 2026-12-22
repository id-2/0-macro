import { loadMarkdownDocument } from '@app/features/block-md/queries/markdown-document';
import { $collectNestedGroup } from '@core/component/LexicalMarkdown/plugins/draggable-block/draggableBlockPlugin';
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

/** The block to move as one top-level node: list items go in a list of
 * their own list's type. */
export function $serializeMovedBlock(
  key: NodeKey
): { nodeId: string; block: SerializedLexicalNode } | undefined {
  const node = $getNodeByKey(key);
  const nodeId = node && $getId(node);
  const nodes = node && $movedNodes(node);
  if (!node || !nodeId || !nodes) return;
  if (!$isListItemNode(node)) return { nodeId, block: $serialize(node) };
  const list = node.getParentOrThrow();
  const { $: _state, ...wrapper } = list.exportJSON();
  return {
    nodeId,
    block: {
      ...wrapper,
      children: nodes.map($serialize),
    } as SerializedLexicalNode,
  };
}

/**
 * Append a block to the end of another document as a separate peer and wait
 * until sync accepts it. Returns the id the block committed with there: its
 * own, unless that document already holds a block with it.
 */
export async function appendBlockToDocument(
  target: {
    source: LiveSyncSource;
    doInitialSync: () => ResultAsync<InitialSync, SyncError>;
  },
  block: SerializedLexicalNode
): Promise<string | undefined> {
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
    editor.setEditorState(
      editor.parseEditorState(JSON.stringify(staged.state.state))
    );
    let movedKey: NodeKey | undefined;
    editor.update(
      () => {
        $updateAllNodeIds(mapping);
        const node = $parseSerializedNode(block);
        $getRoot().append(node);
        const moved = $isListNode(node) ? node.getFirstChild() : node;
        movedKey = moved?.getKey();
      },
      { discrete: true }
    );
    const key = movedKey;
    const nodeId =
      key &&
      editor.getEditorState().read(() => {
        const moved = $getNodeByKey(key);
        return moved ? $getId(moved) : undefined;
      });
    if (!nodeId) return;
    const version = staged.doc.oplogVersion();
    const synced = await staged.syncToLoro({
      ...editor.getEditorState().toJSON(),
    });
    if (synced.isErr()) return;
    const update = staged.doc.export({ mode: 'update', from: version });
    return (await source.pushUpdate([update])) ? nodeId : undefined;
  } finally {
    cleanup();
    staged.dispose();
  }
}

export type MoveOutcome =
  | 'moved'
  /** Moved, but its object still points at this document. */
  | 'link-failed'
  | 'missing'
  | 'readonly'
  | 'failed';

/**
 * Move a block, with what is nested under it, to the end of another markdown
 * document, keeping its id, properties and object: the block goes into the
 * other document first, then leaves this one, and its permanent link follows.
 */
export async function moveBlockToDocument(options: {
  editor: LexicalEditor;
  documentId: string;
  key: NodeKey;
  toDocumentId: string;
}): Promise<MoveOutcome> {
  const { editor, documentId, key, toDocumentId } = options;
  const moved = editor.getEditorState().read(() => $serializeMovedBlock(key));
  if (!moved) return 'missing';
  let target: Awaited<ReturnType<typeof loadMarkdownDocument>>;
  try {
    target = await loadMarkdownDocument(toDocumentId);
  } catch {
    return 'failed';
  }
  try {
    if (!target.permissions.canEdit) return 'readonly';
    const nodeId = await appendBlockToDocument(target, moved.block);
    if (!nodeId) return 'failed';
    let removed = false;
    editor.update(
      () => {
        const node = $getNodeByKey(key);
        const nodes = node && $movedNodes(node);
        if (!nodes) return;
        const list = node.getParent();
        for (const each of nodes) each.remove();
        if ($isListNode(list) && list.getChildrenSize() === 0) list.remove();
        removed = true;
      },
      { discrete: true, tag: HISTORY_PUSH_TAG }
    );
    if (!removed) return 'missing';
    const result = await storageServiceClient.moveDocumentObject({
      documentId,
      nodeId: moved.nodeId,
      toDocumentId,
      toNodeId: nodeId,
    });
    return result.isOk() ? 'moved' : 'link-failed';
  } finally {
    target.source.cleanup();
  }
}
