// @vitest-environment jsdom
import { LoroManager } from '@rox-one/collaboration/collab/manager';
import { $updateAllNodeIds, nodeIdPlugin } from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { serializedEditorStateToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
  type LexicalEditor,
  type NodeKey,
  ParagraphNode,
  type SerializedEditorState,
  TextNode,
} from 'lexical';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  $applyDocumentMetadataFromSerialized,
  $getDocumentMetadata,
  documentMetadataPlugin,
} from './plugins/document-metadata/documentMetadataPlugin';
import {
  loroSyncState,
  prepareMarkdownVersionUpgrade,
  recordChangedBlocks,
} from './utils';
import { MARKDOWN_VERSION_COUNTER } from './version';

vi.mock('@core/constant/featureFlags', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ENABLE_MARKDOWN_SEARCH_TEXT: true,
}));

// utils.ts imports the plugin barrel, whose leaves open the storage and
// connection-gateway sockets on import.
vi.mock('@service-storage/websocket', () => ({
  storageWS: { reconnectIfDisconnected: vi.fn() },
  createWebSocketJob: vi.fn(),
}));
vi.mock('@service-connection/websocket', () => ({
  ws: { addEventListener: vi.fn(), send: vi.fn() },
  state: () => 'closed',
  createConnectionBlockWebsocketEffect: vi.fn(),
  createConnectionWebsocketEffect: vi.fn(),
}));

type StoredBlock = { $?: { id?: string; searchText?: string } };
type LoroOp = { content: { key?: unknown; value?: unknown } };

let cleanups: Array<() => void> = [];

afterEach(() => {
  for (const cleanup of cleanups) cleanup();
  cleanups = [];
});

function newMappings() {
  return { idToNodeKeyMap: new Map(), nodeKeyToIdMap: new Map() };
}

function newEditor() {
  const editor = createEditor({
    onError: (error) => {
      throw error;
    },
  });
  cleanups.push(
    nodeIdPlugin({ nodes: [ParagraphNode, TextNode], mappings: newMappings() })(
      editor
    ),
    documentMetadataPlugin({})(editor)
  );
  return editor;
}

/** A body as the API stores it: node ids, and no searchText or version. */
function apiBody(paragraphs: string[]): SerializedEditorState {
  const source = createEditor({
    onError: (error) => {
      throw error;
    },
  });
  source.update(
    () => {
      $getRoot().append(
        ...paragraphs.map((text) =>
          $createParagraphNode().append($createTextNode(text))
        )
      );
      $updateAllNodeIds(newMappings());
    },
    { discrete: true }
  );
  return source.getEditorState().toJSON();
}

/**
 * Opens `body` from a real Loro document and writes the editor's state the
 * way CollabProvider does: built against the stored state, comparing only the
 * blocks changed since the last write.
 */
async function openStored(body: SerializedEditorState) {
  const manager: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'document',
  });
  const snapshot = await serializedEditorStateToLoroSnapshot(body);
  if (!snapshot) throw new Error('no snapshot');
  expect((await manager.initializeFromSnapshot(snapshot)).isOk()).toBe(true);

  const stored = () =>
    manager.state?.state as unknown as SerializedEditorState | undefined;
  const documentMetadata = () => stored()?.root.$?.documentMetadata;
  const editor = newEditor();
  editor.setEditorState(editor.parseEditorState(stored()!));

  let changed = new Set<NodeKey>();
  cleanups.push(
    editor.registerUpdateListener(
      ({ editorState, dirtyElements, dirtyLeaves }) =>
        recordChangedBlocks(editorState, dirtyElements, dirtyLeaves, changed)
    )
  );

  return {
    editor,
    /**
     * Registers a transform, as a plugin mounting after load does: Lexical then
     * marks every text node dirty, without changing it, in an update it commits
     * after the current task.
     */
    async markTextDirty() {
      cleanups.push(editor.registerNodeTransform(TextNode, () => {}));
      await new Promise((resolve) => setTimeout(resolve, 0));
      expect(changed.size).toBeGreaterThan(0);
    },
    /** Writes the editor's state and returns the Loro ops it produced. */
    async write(options: { compareAll?: boolean } = {}) {
      const from = manager.doc.oplogVersion();
      const changedBlocks = options.compareAll ? undefined : changed;
      changed = new Set();
      const previous = stored();
      const next = loroSyncState(editor.getEditorState(), {
        stored: previous,
        changedBlocks,
      });
      const stage = previous && prepareMarkdownVersionUpgrade(previous, next);
      const result = await manager.syncToLoro(
        next as never,
        stage ? { beforeHistoryExcluded: stage as never } : undefined
      );
      expect(result.isOk()).toBe(true);
      return manager.doc
        .exportJsonUpdates(from)
        .changes.flatMap((change) => change.ops as LoroOp[]);
    },
    searchTexts() {
      const blocks = (stored()?.root.children ?? []) as StoredBlock[];
      return blocks.map((block) => block.$?.searchText);
    },
    documentMetadata,
    version() {
      return (documentMetadata() as { version?: number } | undefined)?.version;
    },
  };
}

function writesTo(ops: LoroOp[], field: string) {
  return ops
    .filter((op) => op.content.key === field)
    .map((op) => op.content.value);
}

function searchTextWrites(ops: LoroOp[]) {
  return writesTo(ops, 'searchText');
}

function editFirstParagraph(editor: LexicalEditor, text: string) {
  editor.update(
    () => {
      $getRoot()
        .getFirstChildOrThrow<ParagraphNode>()
        .getFirstChildOrThrow<TextNode>()
        .setTextContent(text);
    },
    { discrete: true }
  );
}

function bodyWithMetadata(text: string, documentMetadata: unknown) {
  const body = apiBody([text]);
  body.root.$ = { ...body.root.$, documentMetadata };
  return body;
}

function setEditorMetadata(
  editor: LexicalEditor,
  documentMetadata: { version?: number; environmentTags?: string[] }
) {
  const { root } = editor.getEditorState().toJSON();
  editor.update(
    () => {
      $applyDocumentMetadataFromSerialized({
        root: { ...root, $: { ...root.$, documentMetadata } },
      });
    },
    { discrete: true }
  );
}

describe('loroSyncState derived fields', () => {
  it('writes nothing for an API body the editor only marked dirty', async () => {
    const doc = await openStored(apiBody(['First', 'Second', 'Third']));

    await doc.markTextDirty();

    expect(await doc.write()).toEqual([]);
    expect(await doc.write({ compareAll: true })).toEqual([]);
    expect(doc.searchTexts()).toEqual([undefined, undefined, undefined]);
    expect(doc.version()).toBeUndefined();
  });

  it('corrects a stored searchText that no longer matches its block', async () => {
    // Concurrent edits to one block merge its text but keep one searchText.
    const body = apiBody(['Merged text', 'Other']);
    const merged = body.root.children[0] as StoredBlock;
    merged.$ = { ...merged.$, searchText: 'Merged' };
    const doc = await openStored(body);

    await doc.markTextDirty();

    expect(searchTextWrites(await doc.write())).toEqual(['Merged text']);
    expect(doc.searchTexts()).toEqual(['Merged text', undefined]);
    expect(doc.version()).toBeUndefined();
  });

  it('writes searchText only for the block an edit changed', async () => {
    const doc = await openStored(apiBody(['First', 'Second', 'Third']));

    doc.editor.update(
      () => {
        const second = $getRoot().getChildAtIndex<ParagraphNode>(1)!;
        second.getFirstChildOrThrow<TextNode>().setTextContent('Second edit');
      },
      { discrete: true }
    );

    expect(searchTextWrites(await doc.write())).toEqual(['Second edit']);
    expect(doc.searchTexts()).toEqual([undefined, 'Second edit', undefined]);
    expect(doc.version()).toBe(MARKDOWN_VERSION_COUNTER);
  });

  it('writes searchText for a new or pasted block', async () => {
    const doc = await openStored(apiBody(['First', 'Third']));

    doc.editor.update(
      () => {
        $getRoot()
          .getFirstChildOrThrow()
          .insertAfter(
            $createParagraphNode().append($createTextNode('Pasted'))
          );
      },
      { discrete: true }
    );

    expect(searchTextWrites(await doc.write())).toEqual(['Pasted']);
    expect(doc.searchTexts()).toEqual([undefined, 'Pasted', undefined]);
  });

  it('keeps stored searchText current where the body already had it', async () => {
    const doc = await openStored(apiBody(['First', 'Second']));
    await doc.write({ compareAll: true });
    doc.editor.update(
      () => {
        const first = $getRoot().getFirstChildOrThrow<ParagraphNode>();
        first.getFirstChildOrThrow<TextNode>().setTextContent('First edit');
      },
      { discrete: true }
    );
    expect(searchTextWrites(await doc.write())).toEqual(['First edit']);

    doc.editor.update(
      () => {
        const second = $getRoot().getChildAtIndex<ParagraphNode>(1)!;
        second.getFirstChildOrThrow<TextNode>().setTextContent('Second edit');
      },
      { discrete: true }
    );

    expect(searchTextWrites(await doc.write())).toEqual(['Second edit']);
    expect(doc.searchTexts()).toEqual(['First edit', 'Second edit']);
  });
});

describe('loroSyncState document metadata', () => {
  it('upgrades legacy metadata on the first text edit without rewriting other fields', async () => {
    const metadata = {
      version: MARKDOWN_VERSION_COUNTER - 1,
      environmentTags: ['preview', 7],
      formatOptions: { indent: 'tabs', wrap: false },
    };
    const doc = await openStored(bodyWithMetadata('First', metadata));
    await doc.markTextDirty();
    expect(await doc.write()).toEqual([]);

    editFirstParagraph(doc.editor, 'First edit');
    const ops = await doc.write();
    const upgraded = { ...metadata, version: MARKDOWN_VERSION_COUNTER };
    expect(searchTextWrites(ops)).toEqual(['First edit']);
    expect(writesTo(ops, 'version')).toEqual([MARKDOWN_VERSION_COUNTER]);
    expect(writesTo(ops, 'documentMetadata')).toEqual([]);
    expect(doc.documentMetadata()).toEqual(upgraded);
  });

  it.each([
    { kind: 'a string', value: '  opaque metadata\n' },
    { kind: 'an array', value: ['future format', { option: 42 }] },
    { kind: 'a number', value: 42 },
    {
      kind: 'an object with a string version',
      value: { version: '1', option: 'tabs' },
    },
    {
      kind: 'an object with a null version',
      value: { version: null, option: 'tabs' },
    },
  ])(
    'preserves document metadata stored as $kind without staging it',
    async ({ value }) => {
      const body = bodyWithMetadata('First', value);
      const candidate = {
        root: {
          ...body.root,
          $: { documentMetadata: { version: MARKDOWN_VERSION_COUNTER } },
        },
      };
      expect(prepareMarkdownVersionUpgrade(body, candidate)).toBeUndefined();

      const doc = await openStored(body);
      expect(doc.documentMetadata()).toEqual(value);
      const original = JSON.stringify(doc.documentMetadata());

      editFirstParagraph(doc.editor, 'First edit');
      const ops = await doc.write();
      expect(searchTextWrites(ops)).toEqual(['First edit']);
      expect(writesTo(ops, 'documentMetadata')).toEqual([]);
      expect(writesTo(ops, 'version')).toEqual([]);
      expect(JSON.stringify(doc.documentMetadata())).toBe(original);
    }
  );

  it('writes no ops on opening a blank note with opaque metadata', async () => {
    const value = ['opaque format'];
    const doc = await openStored(bodyWithMetadata('', value));
    // Reading the version can normalize the editor's parsed metadata.
    doc.editor.read(() => $getDocumentMetadata());

    expect(await doc.write({ compareAll: true })).toEqual([]);
    expect(doc.documentMetadata()).toEqual(value);
  });

  it('keeps a newer stored version and its fields when the editor has an older stamp', async () => {
    const metadata = {
      version: MARKDOWN_VERSION_COUNTER + 1,
      formatOptions: { indent: 'tabs' },
    };
    const doc = await openStored(bodyWithMetadata('First', metadata));
    setEditorMetadata(doc.editor, { version: MARKDOWN_VERSION_COUNTER });

    editFirstParagraph(doc.editor, 'First edit');
    const ops = await doc.write();
    expect(searchTextWrites(ops)).toEqual(['First edit']);
    expect(writesTo(ops, 'documentMetadata')).toEqual([]);
    expect(doc.documentMetadata()).toEqual(metadata);
  });

  it('saves explicit tag changes without dropping other metadata', async () => {
    const metadata = {
      version: MARKDOWN_VERSION_COUNTER,
      formatOptions: { indent: 'tabs' },
    };
    const doc = await openStored(
      bodyWithMetadata('First', { ...metadata, environmentTags: ['preview'] })
    );

    setEditorMetadata(doc.editor, { environmentTags: ['preview', 'internal'] });
    await doc.write();
    expect(doc.documentMetadata()).toEqual({
      ...metadata,
      environmentTags: ['preview', 'internal'],
    });

    setEditorMetadata(doc.editor, { environmentTags: undefined });
    await doc.write();
    expect(doc.documentMetadata()).toEqual(metadata);
  });
});
