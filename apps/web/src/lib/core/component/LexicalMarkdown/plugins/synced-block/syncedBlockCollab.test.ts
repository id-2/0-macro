import { $reconcileLexicalState } from '@core/component/LexicalMarkdown/collaboration/reconcile';
import { registerRichText } from '@lexical/rich-text';
import { SyncDirection } from '@loro-mirror/core';
import {
  createLoroManager,
  type LoroManager,
} from '@rox-one/collaboration/collab/manager';
import {
  COLLABORATION_TAG,
  type NodeIdMappings,
  nodeIdPlugin,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import {
  NodeReplacements,
  SupportedNodeTypes,
} from '@rox-one/lexical-core/node-list';
import {
  $getId,
  $setId,
  INITIALIZE_DOCUMENT_IDS,
} from '@rox-one/lexical-core/plugins/nodeIdPlugin';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  $isElementNode,
  $isParagraphNode,
  $isTextNode,
  createEditor,
  type LexicalEditor,
  type SerializedEditorState,
} from 'lexical';
import { LoroDoc } from 'loro-crdt';
import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  registerSyncedBlockScope,
  type SyncedBlockScopeState,
} from './syncedBlockScope';

/** Marks editor updates applied from Loro, so they are not sent back. */
const FROM_LORO_TAG = 'from-loro';

type Client = {
  editor: LexicalEditor;
  manager: LoroManager<typeof MARKDOWN_LORO_SCHEMA>;
  syncs: Promise<unknown>[];
};

const cleanups: Array<() => void> = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
  document.body.innerHTML = '';
});

/** One client of the source document, wired as `CollabProvider` wires it. */
async function connect(name: string, snapshot?: Uint8Array): Promise<Client> {
  const editor = createEditor({
    namespace: name,
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
    onError: (error) => {
      throw error;
    },
  });
  const mappings: NodeIdMappings = {
    idToNodeKeyMap: new Map(),
    nodeKeyToIdMap: new Map(),
  };
  const root = document.createElement('div');
  root.contentEditable = 'true';
  document.body.append(root);
  editor.setRootElement(root);
  cleanups.push(registerRichText(editor));
  cleanups.push(nodeIdPlugin({ nodes: SupportedNodeTypes, mappings })(editor));

  let manager!: Client['manager'];
  createRoot(() => {
    manager = createLoroManager(MARKDOWN_LORO_SCHEMA, { documentId: 'source' });
  });
  await manager.initializeFromSnapshot(
    snapshot ?? new LoroDoc().export({ mode: 'snapshot' })
  );
  if (snapshot) {
    // As `initializeEditorWithVersionedState` does; that module pulls in UI.
    const state = manager.state?.state as unknown as SerializedEditorState;
    editor.setEditorState(editor.parseEditorState(state));
    editor.dispatchCommand(INITIALIZE_DOCUMENT_IDS, undefined);
  }

  const syncs: Promise<unknown>[] = [];
  editor.registerUpdateListener(({ editorState, tags, mutatedNodes }) => {
    if (tags.has(FROM_LORO_TAG) || !mutatedNodes?.size) return;
    syncs.push(manager.syncToLoro(editorState.toJSON() as never));
  });
  manager.onStateChange((update) => {
    if (update.metadata.direction === SyncDirection.TO_LORO) return;
    editor.update(
      () => {
        $reconcileLexicalState(
          editor.getEditorState().toJSON(),
          update.state as unknown as SerializedEditorState,
          mappings,
          () => manager.peerIdStr
        );
      },
      { discrete: true, tag: [FROM_LORO_TAG, COLLABORATION_TAG] }
    );
    editor.dispatchCommand(INITIALIZE_DOCUMENT_IDS, undefined);
  });
  return { editor, manager, syncs };
}

/** Deliver each client's edits to the other, as the sync service would. */
async function exchange(a: Client, b: Client) {
  await Promise.all([...a.syncs, ...b.syncs]);
  const fromA = a.manager.doc.export({ mode: 'update' });
  const fromB = b.manager.doc.export({ mode: 'update' });
  a.manager.doc.import(fromB);
  b.manager.doc.import(fromA);
  await Promise.all([...a.syncs, ...b.syncs]);
}

function texts(editor: LexicalEditor) {
  return editor.read(() =>
    $getRoot()
      .getChildren()
      .filter($isParagraphNode)
      .map((node) => [$getId(node), node.getTextContent()])
  );
}

/** Type `text` at `offset` of the shared paragraph, as a person would. */
function type(editor: LexicalEditor, offset: 'start' | 'end', text: string) {
  editor.update(
    () => {
      const shared = $getRoot()
        .getChildren()
        .find((node) => $getId(node) === 'shared');
      if (!$isElementNode(shared)) throw new Error('no shared paragraph');
      const leaf = shared.getFirstChild();
      if (!$isTextNode(leaf)) throw new Error('no text');
      const at = offset === 'start' ? 0 : leaf.getTextContentSize();
      leaf.select(at, at).insertText(text);
    },
    { discrete: true }
  );
}

describe('a synced block edited from two clients at once', () => {
  it('merges an edit made through the embed with one made in the source', async () => {
    // The source document, as the sync service first serves it.
    const seed = await connect('seed');
    seed.editor.update(
      () => {
        for (const id of ['before', 'shared', 'after']) {
          const paragraph = $createParagraphNode();
          paragraph.append($createTextNode(`${id} text`));
          $setId(paragraph, id);
          $getRoot().append(paragraph);
        }
      },
      { discrete: true }
    );
    await Promise.all(seed.syncs);
    const snapshot = seed.manager.doc.export({ mode: 'snapshot' });

    // Client A opens the source document; client B shows its block embedded
    // in another document.
    const source = await connect('source', snapshot);
    const embed = await connect('embed', snapshot);
    const states: SyncedBlockScopeState[] = [];
    cleanups.push(
      registerSyncedBlockScope(embed.editor, {
        nodeId: 'shared',
        onChange: (state) => states.push(state),
      })
    );

    type(source.editor, 'end', ' from the source');
    type(embed.editor, 'start', 'Embedded: ');
    await exchange(source, embed);

    const merged = 'Embedded: shared text from the source';
    const expected = [
      ['before', 'before text'],
      ['shared', merged],
      ['after', 'after text'],
    ];
    // Loro delivers imported changes asynchronously.
    await vi.waitFor(() => {
      expect(texts(source.editor)).toEqual(expected);
      expect(texts(embed.editor)).toEqual(expected);
    });
    expect(states.at(-1)).toEqual({ status: 'ready', markdown: merged });
  });

  it('shows the embed as unavailable once the source deletes the block', async () => {
    const seed = await connect('seed');
    seed.editor.update(
      () => {
        const paragraph = $createParagraphNode();
        paragraph.append($createTextNode('shared text'));
        $setId(paragraph, 'shared');
        $getRoot().append(paragraph, $createParagraphNode());
      },
      { discrete: true }
    );
    await Promise.all(seed.syncs);
    const snapshot = seed.manager.doc.export({ mode: 'snapshot' });
    const source = await connect('source', snapshot);
    const embed = await connect('embed', snapshot);
    const states: SyncedBlockScopeState[] = [];
    cleanups.push(
      registerSyncedBlockScope(embed.editor, {
        nodeId: 'shared',
        onChange: (state) => states.push(state),
      })
    );
    expect(states.at(-1)).toEqual({ status: 'ready', markdown: 'shared text' });

    source.editor.update(
      () => {
        $getRoot()
          .getChildren()
          .find((node) => $getId(node) === 'shared')
          ?.remove();
      },
      { discrete: true }
    );
    await exchange(source, embed);

    await vi.waitFor(() =>
      expect(states.at(-1)).toEqual({ status: 'missing' })
    );
  });
});
