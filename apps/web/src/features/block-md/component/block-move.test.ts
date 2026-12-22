import {
  $createListItemNode,
  $createListNode,
  $isListItemNode,
  $isListNode,
} from '@lexical/list';
import {
  createLoroDoc,
  LoroManager,
} from '@rox-one/collaboration/collab/manager';
import type { LiveSyncSource } from '@rox-one/collaboration/collab/source';
import {
  $getId,
  $setId,
  type NodeIdMappings,
  NodeReplacements,
  nodeIdPlugin,
  SupportedNodeTypes,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { markdownToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  $isElementNode,
  createEditor,
  type LexicalNode,
} from 'lexical';
import { okAsync } from 'neverthrow';
import { describe, expect, it, vi } from 'vitest';
import { $serializeMovedBlock, appendBlockToDocument } from './block-move';

function markdownEditor() {
  const editor = createEditor({
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
    onError: (error) => {
      throw error;
    },
  });
  const mappings: NodeIdMappings = {
    idToNodeKeyMap: new Map(),
    nodeKeyToIdMap: new Map(),
  };
  nodeIdPlugin({ nodes: SupportedNodeTypes, mappings })(editor);
  return editor;
}

function withId<T extends LexicalNode>(node: T, id: string) {
  $setId(node, id);
  return node;
}

function item(id: string, text: string) {
  return withId($createListItemNode(), id).append($createTextNode(text));
}

/** Ids of the list items under `node`, in document order. */
function $itemIds(node: LexicalNode): (string | null)[] {
  if (!$isElementNode(node)) return [];
  return node.getChildren().flatMap((child) => [
    // A nesting wrapper holds only a list; it is not an item of its own.
    ...($isListItemNode(child) && !$isListNode(child.getFirstChild())
      ? [$getId(child)]
      : []),
    ...$itemIds(child),
  ]);
}

/** A target document's snapshot, holding a paragraph with `id`. */
async function targetSnapshot(id: string) {
  const seed = await markdownToLoroSnapshot('Existing');
  if (!seed) throw new Error('Missing snapshot');
  const manager: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'target',
  });
  await manager.initializeFromSnapshot(seed);
  const editor = markdownEditor();
  editor.update(
    () =>
      $getRoot().append(
        withId($createParagraphNode(), id).append($createTextNode('Taken'))
      ),
    { discrete: true }
  );
  await manager.syncToLoro({ ...editor.getEditorState().toJSON() });
  const snapshot = manager.doc.export({ mode: 'snapshot' });
  manager.dispose();
  return snapshot;
}

/** Push into a fake target; returns the committed id and the merged blocks. */
async function append(
  snapshot: Uint8Array,
  block: ReturnType<typeof $serializeMovedBlock>,
  acked = true
) {
  const pushed: Uint8Array[] = [];
  const source = {
    documentId: 'target',
    pushUpdate: vi.fn(async (updates: Uint8Array[]) => {
      pushed.push(...updates);
      return acked;
    }),
  } as unknown as LiveSyncSource;
  const nodeId = await appendBlockToDocument(
    {
      source,
      doInitialSync: () => okAsync({ snapshot, awareness: new Uint8Array() }),
    },
    block!.block
  );
  const doc = createLoroDoc();
  doc.import(snapshot);
  for (const update of pushed) doc.import(update);
  const merged: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'target',
  });
  await merged.initializeFromSnapshot(doc.export({ mode: 'snapshot' }));
  doc.free();
  const editor = markdownEditor();
  editor.setEditorState(
    editor.parseEditorState(JSON.stringify(merged.state!.state))
  );
  const blocks = editor.getEditorState().read(() =>
    $getRoot()
      .getChildren()
      .map((node) =>
        $isListNode(node)
          ? $itemIds(node)
          : [$getId(node), node.getTextContent()]
      )
  );
  merged.dispose();
  return { nodeId, blocks, pushed };
}

describe('appendBlockToDocument', () => {
  it('appends a list item with its nested items, keeping their ids', async () => {
    const source = markdownEditor();
    source.update(
      () =>
        $getRoot().append(
          $createListNode('bullet').append(
            item('first', 'First'),
            item('moved', 'Moved'),
            $createListItemNode().append(
              $createListNode('bullet').append(item('child', 'Child'))
            ),
            item('after', 'After')
          )
        ),
      { discrete: true }
    );
    const movedKey = source.getEditorState().read(() => {
      const list = $getRoot().getFirstChildOrThrow();
      if (!$isListNode(list)) throw new Error('Expected a list');
      return list.getChildren()[1]!.getKey();
    });
    const block = source
      .getEditorState()
      .read(() => $serializeMovedBlock(movedKey));
    expect(block?.nodeId).toBe('moved');

    const { nodeId, blocks } = await append(await targetSnapshot('p1'), block);

    expect(nodeId).toBe('moved');
    expect(blocks.at(-1)).toEqual(['moved', 'child']);
    expect(blocks.at(-2)).toEqual(['p1', 'Taken']);
  });

  it('gives the block a new id when the target already holds its id', async () => {
    const source = markdownEditor();
    source.update(
      () =>
        $getRoot().append(
          withId($createParagraphNode(), 'p1').append($createTextNode('Moved'))
        ),
      { discrete: true }
    );
    const key = source
      .getEditorState()
      .read(() => $getRoot().getFirstChildOrThrow().getKey());
    const block = source.getEditorState().read(() => $serializeMovedBlock(key));

    const { nodeId, blocks } = await append(await targetSnapshot('p1'), block);

    expect(nodeId).toBeTruthy();
    expect(nodeId).not.toBe('p1');
    expect(blocks.slice(-2)).toEqual([
      ['p1', 'Taken'],
      [nodeId, 'Moved'],
    ]);
  });

  it('reports nothing committed when sync does not accept the block', async () => {
    const source = markdownEditor();
    source.update(
      () =>
        $getRoot().append(
          withId($createParagraphNode(), 'p2').append($createTextNode('Moved'))
        ),
      { discrete: true }
    );
    const key = source
      .getEditorState()
      .read(() => $getRoot().getFirstChildOrThrow().getKey());
    const block = source.getEditorState().read(() => $serializeMovedBlock(key));

    const { nodeId } = await append(await targetSnapshot('p1'), block, false);

    expect(nodeId).toBeUndefined();
  });
});
