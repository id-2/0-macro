// @vitest-environment jsdom
import { LoroManager } from '@rox-one/collaboration/collab/manager';
import {
  $addSharedPeer,
  $createCommentNode,
  $createDocumentCardNode,
  $getLocal,
  $setId,
  $setLocal,
  $setPeerId,
  $updateAllNodeIds,
  CommentNode,
  type DocumentCardData,
  DocumentCardNode,
  LOCAL_STATUS_TAG,
  nodeIdPlugin,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { serializedEditorStateToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  $nodesOfType,
  createEditor,
  type NodeKey,
  ParagraphNode,
  type SerializedEditorState,
  TextNode,
} from 'lexical';
import {
  LoroDoc,
  LoroList,
  LoroMap,
  LoroMovableList,
  LoroText,
  UndoManager,
} from 'loro-crdt';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  type ListEditHistory,
  observeListEdits,
  type RecoveredListEdit,
} from './collaboration/list-edit-recovery';
import { $reconcileLexicalState } from './collaboration/reconcile';
import { $writeRecords, readRecords } from './collaboration/workspace-state';
import { documentMetadataPlugin } from './plugins/document-metadata/documentMetadataPlugin';
import { loroSyncState, recordChangedBlocks } from './utils';
import { MARKDOWN_VERSION_COUNTER } from './version';

vi.mock('@core/constant/featureFlags', async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ENABLE_MARKDOWN_SEARCH_TEXT: true,
  // The stamp checked here is the current version's, written with this on.
  ENABLE_NEW_DOCUMENT_BLOCKS: true,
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
type StoredRoot = { $?: { documentMetadata?: { version?: number } } };
type LoroOp = { content: { key?: unknown; value?: unknown } };

let cleanups: Array<() => void> = [];

afterEach(() => {
  for (const cleanup of cleanups) cleanup();
  cleanups = [];
});

function newMappings() {
  return { idToNodeKeyMap: new Map(), nodeKeyToIdMap: new Map() };
}

function newEditor(mappings = newMappings()) {
  const editor = createEditor({
    nodes: [CommentNode, DocumentCardNode],
    onError: (error) => {
      throw error;
    },
  });
  cleanups.push(
    nodeIdPlugin({
      nodes: [ParagraphNode, TextNode, DocumentCardNode],
      mappings,
    })(editor),
    documentMetadataPlugin({})(editor)
  );
  return editor;
}

/** A body as the API stores it: node ids, and no searchText or version. */
function apiBody(
  paragraphs: string[],
  cards: DocumentCardData[] = []
): SerializedEditorState {
  const source = createEditor({
    nodes: [DocumentCardNode],
    onError: (error) => {
      throw error;
    },
  });
  source.update(
    () => {
      $getRoot().append(
        ...paragraphs.map((text) =>
          $createParagraphNode().append($createTextNode(text))
        ),
        ...cards.map($createDocumentCardNode)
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
async function openStored(
  body: SerializedEditorState | Uint8Array,
  editorBody?: SerializedEditorState
) {
  const manager: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'document',
    ownsTelemetry: false,
  });
  cleanups.push(() => manager.dispose());
  const snapshot =
    body instanceof Uint8Array
      ? body
      : await serializedEditorStateToLoroSnapshot(body);
  if (!snapshot) throw new Error('no snapshot');
  expect((await manager.initializeFromSnapshot(snapshot)).isOk()).toBe(true);

  const stored = () =>
    manager.state?.state as unknown as SerializedEditorState | undefined;
  const mappings = newMappings();
  const editor = newEditor(mappings);
  editor.setEditorState(editor.parseEditorState(editorBody ?? stored()!));
  editor.update(() => $updateAllNodeIds(mappings), { discrete: true });

  let changed = new Set<NodeKey>();
  cleanups.push(
    editor.registerUpdateListener(
      ({ editorState, dirtyElements, dirtyLeaves }) =>
        recordChangedBlocks(editorState, dirtyElements, dirtyLeaves, changed)
    )
  );

  return {
    editor,
    manager,
    stored,
    receive(update: Uint8Array) {
      expect(manager.importUpdate(update).isOk()).toBe(true);
      editor.update(
        () => {
          $reconcileLexicalState(
            editor.getEditorState().toJSON(),
            stored()!,
            mappings,
            () => manager.peerIdStr
          );
        },
        { discrete: true, tag: 'from-loro' }
      );
    },
    async writeFromOldPeer(body: SerializedEditorState) {
      expect((await manager.syncToLoro(body as never)).isOk()).toBe(true);
    },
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
      const next = loroSyncState(editor.getEditorState(), {
        stored: stored(),
        changedBlocks,
      });
      expect((await manager.syncToLoro(next as never)).isOk()).toBe(true);
      return manager.doc
        .exportJsonUpdates(from)
        .changes.flatMap((change) => change.ops as LoroOp[]);
    },
    searchTexts() {
      const blocks = (stored()?.root.children ?? []) as StoredBlock[];
      return blocks.map((block) => block.$?.searchText);
    },
    version() {
      return (stored()?.root as StoredRoot | undefined)?.$?.documentMetadata
        ?.version;
    },
  };
}

function bodyWithCommentMarks(legacy: Array<boolean | undefined>) {
  const editor = createEditor({ nodes: [CommentNode] });
  editor.update(
    () => {
      const paragraph = $createParagraphNode();
      for (const [index, local] of legacy.entries()) {
        const mark = $createCommentNode({ ids: [`mark-${index}`] });
        $setId(mark, 'historical-mark');
        $setPeerId(mark, '1');
        $addSharedPeer(mark, '2');
        if (local !== undefined) $setLocal(mark, local);
        paragraph.append(mark.append($createTextNode('marked')));
      }
      paragraph.append($createTextNode(' trailing text'));
      $getRoot().append(
        paragraph,
        $createParagraphNode().append($createTextNode('other paragraph'))
      );
      $updateAllNodeIds(newMappings());
    },
    { discrete: true }
  );
  return editor.getEditorState().toJSON();
}

function physicalMarks(manager: LoroManager) {
  const blocks = manager.doc.getMap('root').get('children');
  if (!(blocks instanceof LoroMovableList)) throw new Error('Missing blocks');
  return blocks.toArray().flatMap((block) => {
    if (!(block instanceof LoroMap)) return [];
    const children = block.get('children');
    if (!(children instanceof LoroMovableList)) return [];
    return children.toArray().flatMap((node) => {
      if (!(node instanceof LoroMap) || node.get('type') !== 'comment-mark') {
        return [];
      }
      const metadata = node.get('$');
      if (!(metadata instanceof LoroMap)) throw new Error('Missing mark state');
      return [{ container: node.id, metadata: metadata.toJSON() }];
    });
  });
}

function localWrites(ops: LoroOp[]) {
  return ops.filter((op) => op.content.key === 'local');
}

describe('loroSyncState peer-local ownership', () => {
  it.each([undefined, true, false])(
    'keeps the stored local value (%s) across writes from different peers',
    async (legacyLocal) => {
      const first = await openStored(bodyWithCommentMarks([legacyLocal]));
      const second = await openStored(
        first.manager.doc.export({ mode: 'snapshot' })
      );
      first.manager.doc.setPeerId(1n);
      second.manager.doc.setPeerId(2n);

      for (const [peer, runtimeLocal] of [
        [first, true],
        [second, false],
      ] as const) {
        peer.editor.update(
          () => $setLocal($nodesOfType(CommentNode)[0], runtimeLocal),
          { discrete: true, tag: LOCAL_STATUS_TAG }
        );
      }

      for (const [writer, receiver, runtimeLocal] of [
        [first, second, true],
        [second, first, false],
        [first, second, true],
      ] as const) {
        expect(await writer.write({ compareAll: true })).toEqual([]);

        writer.editor.update(
          () => {
            const other = $getRoot().getLastChildOrThrow<ParagraphNode>();
            other.getFirstChildOrThrow<TextNode>().spliceText(0, 0, 'new ');
          },
          { discrete: true }
        );
        const from = writer.manager.doc.oplogVersion();
        const ops = await writer.write();
        expect(ops.length).toBeGreaterThan(0);
        expect(localWrites(ops)).toEqual([]);
        expect(
          physicalMarks(writer.manager).map((mark) => mark.metadata)
        ).toEqual([
          {
            id: 'historical-mark',
            peerId: '1',
            sharedPeerIds: ['2'],
            ...(legacyLocal !== undefined && { local: legacyLocal }),
          },
        ]);
        expect(
          writer.editor
            .getEditorState()
            .read(() => $getLocal($nodesOfType(CommentNode)[0]))
        ).toBe(runtimeLocal);

        receiver.receive(writer.manager.doc.export({ mode: 'update', from }));
        expect(
          receiver.editor
            .getEditorState()
            .read(() => $getLocal($nodesOfType(CommentNode)[0]))
        ).toBe(!runtimeLocal);
      }
    }
  );

  it('omits local on new marks and when a move recreates the mark in a different list', async () => {
    const doc = await openStored(bodyWithCommentMarks([false]));
    const [before] = physicalMarks(doc.manager);
    doc.editor.update(
      () => {
        const other = $getRoot().getLastChildOrThrow<ParagraphNode>();
        const existing = $nodesOfType(CommentNode)[0];
        $setLocal(existing, true);
        const added = $createCommentNode({ ids: ['new-mark'] });
        $setId(added, 'new-mark');
        $setPeerId(added, '2');
        $setLocal(added, true);
        other.append(existing, added.append($createTextNode('added')));
      },
      { discrete: true }
    );

    expect(localWrites(await doc.write())).toEqual([]);
    const after = physicalMarks(doc.manager);
    expect(after.map((mark) => mark.metadata)).toEqual([
      { id: 'historical-mark', peerId: '1', sharedPeerIds: ['2'] },
      { id: 'new-mark', peerId: '2' },
    ]);
    expect(after[0].container).not.toBe(before.container);
    expect(
      doc.editor
        .getEditorState()
        .read(() => $nodesOfType(CommentNode).map($getLocal))
    ).toEqual([true, true]);
  });

  it('keeps the same stored local field when a mark moves within its list', async () => {
    const doc = await openStored(bodyWithCommentMarks([false]));
    const before = physicalMarks(doc.manager);

    doc.editor.update(
      () => {
        const mark = $nodesOfType(CommentNode)[0];
        $setLocal(mark, true);
        $getRoot().getFirstChildOrThrow<ParagraphNode>().append(mark);
      },
      { discrete: true }
    );

    const ops = await doc.write();
    expect(ops.length).toBeGreaterThan(0);
    expect(localWrites(ops)).toEqual([]);
    expect(physicalMarks(doc.manager)).toEqual(before);
  });

  it('leaves legacy values on each physical sibling when durable IDs collide', async () => {
    const doc = await openStored(bodyWithCommentMarks([true, false]));
    const before = physicalMarks(doc.manager);
    expect(before.map((mark) => mark.metadata.local)).toEqual([true, false]);

    doc.editor.update(
      () => {
        for (const mark of $nodesOfType(CommentNode)) $setLocal(mark, true);
      },
      { discrete: true, tag: LOCAL_STATUS_TAG }
    );

    expect(localWrites(await doc.write({ compareAll: true }))).toEqual([]);
    expect(physicalMarks(doc.manager)).toEqual(expect.arrayContaining(before));
    expect(doc.version()).toBeUndefined();
    expect(doc.searchTexts()).toEqual([undefined, undefined]);

    expect(localWrites(await doc.write({ compareAll: true }))).toEqual([]);
    expect(physicalMarks(doc.manager)).toEqual(expect.arrayContaining(before));
    expect(doc.version()).toBeUndefined();
    expect(doc.searchTexts()).toEqual([undefined, undefined]);
  });
});

function searchTextWrites(ops: LoroOp[]) {
  return ops
    .filter((op) => op.content.key === 'searchText')
    .map((op) => op.content.value);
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

describe('canvas card viewport serialization', () => {
  const cameraFields = new Set<unknown>([
    'previewData',
    'view',
    'x',
    'y',
    'scale',
  ]);
  const canvas = {
    documentId: 'canvas-1',
    documentName: 'Canvas',
    blockName: 'canvas',
    blockParams: { canvas_x: '15', canvas_y: '25', canvas_scale: '100' },
    previewData: { view: { x: 30, y: 40, scale: 100 } },
  };

  it.each([
    [{}, undefined],
    [undefined, {}],
    [null, {}],
  ])(
    'keeps stored canvas preview %j when the editor has %j during a text edit',
    async (storedPreview, editorPreview) => {
      const editorBody = apiBody(
        ['Before'],
        [{ ...canvas, previewData: undefined }]
      );
      const storedBody = structuredClone(editorBody);
      if (storedPreview === undefined) {
        Reflect.deleteProperty(storedBody.root.children[1], 'previewData');
      } else {
        Object.assign(storedBody.root.children[1], {
          previewData: storedPreview,
        });
      }
      Object.assign(editorBody.root.children[1], {
        previewData: editorPreview,
      });
      const doc = await openStored(storedBody, editorBody);
      const card = doc.manager.doc.getByPath('root/children/1');
      if (!(card instanceof LoroMap)) throw new Error('Missing canvas card');
      expect(card.toJSON().previewData).toEqual(storedPreview);

      doc.editor.update(
        () => {
          const paragraph = $getRoot().getFirstChildOrThrow<ParagraphNode>();
          paragraph.getFirstChildOrThrow<TextNode>().setTextContent('After');
        },
        { discrete: true }
      );

      const ops = await doc.write();
      expect(ops.length).toBeGreaterThan(0);
      expect(ops.some((op) => cameraFields.has(op.content.key))).toBe(false);
      expect(card.toJSON().previewData).toEqual(storedPreview);
    }
  );

  it('writes non-viewport preview metadata on an existing canvas card', async () => {
    const body = apiBody(['Before'], [{ ...canvas, previewData: undefined }]);
    Object.assign(body.root.children[1], { previewData: {} });
    const doc = await openStored(body);
    const previewData = { poll: { optionCount: 3 } };
    doc.editor.update(
      () =>
        $getRoot()
          .getLastChildOrThrow<DocumentCardNode>()
          .setPreviewData(previewData),
      { discrete: true }
    );

    const ops = await doc.write();
    expect(
      ops.some(
        (op) => op.content.key === 'poll' || op.content.key === 'previewData'
      )
    ).toBe(true);
    const card = doc.manager.doc.getByPath('root/children/1');
    if (!(card instanceof LoroMap)) throw new Error('Missing canvas card');
    expect(card.toJSON().previewData).toEqual(previewData);
  });

  it.each([true, false])(
    'keeps a stored legacy viewport change or removal while publishing local text and card edits (has view: %s)',
    async (hasView) => {
      const body = apiBody(['Before'], [canvas]);
      const doc = await openStored(body);
      const oldPeer = structuredClone(body);
      const oldPeerView = hasView
        ? { view: { x: 55, y: 65, scale: 125 } }
        : undefined;
      Object.assign(oldPeer.root.children[1], { previewData: oldPeerView });
      await doc.writeFromOldPeer(oldPeer);

      doc.editor.update(
        () => {
          const paragraph = $getRoot().getFirstChildOrThrow<ParagraphNode>();
          paragraph.getFirstChildOrThrow<TextNode>().setTextContent('After');
          const card = $getRoot().getLastChildOrThrow<DocumentCardNode>();
          expect(card.getPreviewData()).toEqual(canvas.previewData);
          card.setPreviewBox(['100%', '500px']);
        },
        { discrete: true }
      );

      const ops = await doc.write();
      expect(ops.some((op) => cameraFields.has(op.content.key))).toBe(false);
      expect(doc.stored()?.root.children).toMatchObject([
        { children: [{ text: 'After' }] },
        { blockParams: canvas.blockParams, previewBox: ['100%', '500px'] },
      ]);
      const storedCard = doc.stored()?.root.children[1] as
        | { previewData?: { view?: unknown } }
        | undefined;
      expect(storedCard?.previewData?.view).toEqual(oldPeerView?.view);
    }
  );

  it('writes new explicit seeds and poll metadata and can delete a canvas card', async () => {
    const poll = {
      documentId: 'form-1',
      documentName: 'Poll',
      blockName: 'form',
      previewData: { poll: { optionCount: 3 } },
    };
    const doc = await openStored(
      apiBody(
        ['Before'],
        [canvas, { ...poll, previewData: { poll: { optionCount: 2 } } }]
      )
    );
    doc.editor.update(
      () => {
        const root = $getRoot();
        const oldCard = root.getChildAtIndex<DocumentCardNode>(1);
        if (!oldCard) throw new Error('Missing existing canvas card');
        oldCard.remove();
        const existingPoll = root.getLastChildOrThrow<DocumentCardNode>();
        existingPoll.setPreviewData(poll.previewData);
        existingPoll.insertBefore(
          $createDocumentCardNode({ ...canvas, documentId: 'canvas-2' })
        );
      },
      { discrete: true }
    );
    await doc.write();
    expect(doc.stored()?.root.children).toMatchObject([
      { children: [{ text: 'Before' }] },
      { documentId: 'canvas-2', previewData: canvas.previewData },
      poll,
    ]);
  });

  it('leaves both stored legacy views alone when Loro updates the last physical card with a duplicate id', async () => {
    const body = apiBody(['Before'], [canvas]);
    const stored = structuredClone(body);
    const first = stored.root.children[1];
    const secondView = { view: { x: 3, y: 4, scale: 125 } };
    const second = Object.assign(structuredClone(first), {
      previewData: secondView,
    });
    stored.root.children.push(second);
    const doc = await openStored(stored, body);
    expect(doc.stored()?.root.children).toHaveLength(3);

    doc.editor.update(
      () => {
        const card = $getRoot().getLastChildOrThrow<DocumentCardNode>();
        card.setPreviewBox(['100%', '500px']);
      },
      { discrete: true }
    );

    const ops = await doc.write();
    expect(ops.some((op) => op.content.key === 'previewBox')).toBe(true);
    expect(ops.some((op) => cameraFields.has(op.content.key))).toBe(false);
    const children = doc.manager.doc.getByPath('root/children');
    if (!(children instanceof LoroMovableList))
      throw new Error('Missing stored list');
    expect(children.toJSON().slice(1)).toMatchObject([
      { previewData: canvas.previewData, previewBox: ['100%', '400px'] },
      { previewData: secondView, previewBox: ['100%', '500px'] },
    ]);
  });
});

function addRecoveryItem(
  list: LoroMovableList,
  id: string,
  value: string,
  wrapperType?: 'link' | 'comment-mark'
) {
  const item = list.insertContainer(0, new LoroMap());
  item.set('type', 'listitem');
  item.setContainer('$', new LoroMap()).set('id', id);
  let parent = item;
  if (wrapperType) {
    parent = item
      .setContainer('children', new LoroMovableList())
      .insertContainer(0, new LoroMap());
    parent.set('type', wrapperType);
  }
  const leaf = parent
    .setContainer('children', new LoroMovableList())
    .insertContainer(0, new LoroMap());
  leaf.set('type', 'text');
  leaf.setContainer('$', new LoroMap()).set('id', 'leaf');
  const text = leaf.setContainer('text', new LoroText());
  if (value) text.insert(0, value);
  return text;
}

async function applyAuthorRecoveryEdit(options: {
  author: LoroDoc;
  mover: LoroDoc;
  original: LoroText;
  second: LoroText | undefined;
  undo: UndoManager | undefined;
  change: string;
}) {
  const { author, mover, original, second, undo, change } = options;
  if (change === 'format') {
    author.configTextStyle({ bold: { expand: 'after' } });
    original.mark({ start: 0, end: 3 }, 'bold', true);
  } else {
    original.insert(5, change === 'undo emoji insertion' ? '😀' : '!');
  }
  second?.insert(5, '?');
  author.commit({ origin: 'to-loro' });
  await Promise.resolve();
  if (change === 'other origin after acknowledgement') {
    mover.import(author.export({ mode: 'update' }));
  }
  if (
    change === 'undo one insertion' ||
    change === 'undo other origin' ||
    change === 'other origin after acknowledgement'
  ) {
    original.insert(6, '?');
    author.commit({
      origin: change === 'undo one insertion' ? 'to-loro' : 'maintenance',
    });
    await Promise.resolve();
  }
  if (change === 'undo after remote insertion') {
    mover.getText(original.id).insert(0, 'R');
    mover.commit();
    author.import(mover.export({ mode: 'update' }));
    await Promise.resolve();
  }
  if (change === 'undo mixed group after remount') undo?.groupEnd();
  undo?.undo();
  if (undo) await Promise.resolve();
  if (change === 'redo insertion') {
    undo?.redo();
    await Promise.resolve();
  }
}

describe('concurrent list text recovery', () => {
  it.each([
    { change: 'concurrent', incoming: 'draft', notify: true },
    { change: 'concurrent', incoming: '', notify: true },
    { change: 'concurrent', incoming: 'draft!', notify: false },
    { change: 'sequential', incoming: 'revised', notify: false },
    { change: 'other item', incoming: 'draft', notify: false },
    { change: 'duplicate', incoming: 'draft', notify: false },
    { change: 'deleted', incoming: '', notify: false },
    { change: 'multiple', incoming: 'draft', notify: true },
    { change: 'format', incoming: 'revised', notify: false },
    { change: 'link', incoming: 'draft', notify: true },
    { change: 'comment-mark', incoming: 'draft', notify: true },
    { change: 'reset snapshot', incoming: 'draft', notify: true },
    { change: 'reset without local edit', incoming: 'draft', notify: false },
    { change: 'undo insertion', incoming: 'revised', notify: false },
    { change: 'undo one insertion', incoming: 'draft', notify: true },
    { change: 'redo insertion', incoming: 'draft', notify: true },
    {
      change: 'undo after remote insertion',
      incoming: 'revised',
      notify: false,
    },
    { change: 'undo emoji insertion', incoming: 'revised', notify: false },
    { change: 'undo other origin', incoming: 'draft', notify: true },
    {
      change: 'other origin after acknowledgement',
      incoming: 'draft!',
      notify: true,
    },
    {
      change: 'undo mixed group after remount',
      incoming: 'drafX',
      notify: true,
    },
  ])(
    'handles $change replacement with "$incoming"',
    async ({ change, incoming, notify }) => {
      let author = new LoroDoc();
      const wrapperType =
        change === 'link' || change === 'comment-mark' ? change : undefined;
      const items = author.getMovableList('items');
      const original = addRecoveryItem(items, 'item', 'draft', wrapperType);
      const second =
        change === 'multiple'
          ? addRecoveryItem(items, 'second', 'other', wrapperType)
          : undefined;
      author.commit();
      const mover = author.fork();
      const notices: RecoveredListEdit[] = [];
      const history: ListEditHistory = new Map();
      const undo =
        change.startsWith('undo ') || change === 'redo insertion'
          ? new UndoManager(author, { mergeInterval: 0 })
          : undefined;
      if (change === 'undo mixed group after remount') {
        // The live Undo manager survives an observer remount, e.g. History.
        undo?.groupStart();
        original.delete(4, 1);
        original.insert(4, 'X');
        author.commit({ origin: 'to-loro' });
        await Promise.resolve();
        mover.import(author.export({ mode: 'update' }));
        await Promise.resolve();
      }
      let stop = observeListEdits(
        author,
        (edits) => notices.push(...edits),
        undefined,
        { history }
      );
      cleanups.push(() => {
        stop();
        undo?.free();
        author.free();
        mover.free();
      });

      await applyAuthorRecoveryEdit({
        author,
        mover,
        original,
        second,
        undo,
        change,
      });
      if (
        change === 'reset snapshot' ||
        change === 'reset without local edit'
      ) {
        const snapshot = (change === 'reset snapshot' ? author : mover).export({
          mode: 'snapshot',
        });
        stop();
        author.free();
        author = LoroDoc.fromSnapshot(snapshot);
        stop = observeListEdits(
          author,
          (edits) => notices.push(...edits),
          undefined,
          { history }
        );
      }
      if (change === 'sequential')
        mover.import(author.export({ mode: 'update' }));
      mover.getMovableList('items').delete(0, second ? 2 : 1);
      const destination = mover.getMovableList('destination');
      if (change !== 'deleted') {
        addRecoveryItem(
          destination,
          change === 'other item' ? 'other' : 'item',
          incoming,
          wrapperType
        );
        if (second)
          addRecoveryItem(destination, 'second', 'other', wrapperType);
        if (change === 'duplicate')
          addRecoveryItem(destination, 'item', incoming, wrapperType);
      }
      const packet = mover.export({ mode: 'update' });
      const control = author.fork();
      cleanups.push(() => control.free());
      control.import(packet);
      author.import(packet);
      author.import(packet);
      await Promise.resolve();
      const localByChange: Record<string, string> = {
        'undo mixed group after remount': 'draft',
        'other origin after acknowledgement': 'draft!?',
      };
      const expected = notify
        ? [{ local: localByChange[change] ?? 'draft!', incoming }]
        : [];
      if (second) expected.push({ local: 'other?', incoming: 'other' });
      expect(notices).toHaveLength(expected.length);
      expect(notices).toEqual(expect.arrayContaining(expected));
      expect(history.size).toBe(0);
      expect(author.toJSON()).toEqual(control.toJSON());
      expect(author.frontiers()).toEqual(control.frontiers());
    }
  );
});

function replayWrappersFor(scenario: string, index: number): string[] {
  if (scenario === 'nested inline') return ['link', 'comment-mark'];
  if (scenario === 'changed comment IDs') return ['comment-mark'];
  if (
    scenario === 'changed link URL' ||
    scenario === 'changed wrapper ID' ||
    scenario === 'changed wrapper type' ||
    (scenario === 'removed wrapper' && index === 0)
  ) {
    return ['link'];
  }
  return ['link', 'autolink', 'comment-mark'].filter(
    (type) => type === scenario
  );
}

function addReplayList(lists: LoroMovableList, id: string) {
  const list = lists.insertContainer(lists.length, new LoroMap());
  list.set('type', 'list');
  list.setContainer('$', new LoroMap()).set('id', id);
  list.setContainer('children', new LoroMovableList());
}

function addReplayItem(
  doc: LoroDoc,
  index: number,
  value: string,
  scenario: string
) {
  const list = doc.getByPath(`root/children/${index}/children`);
  if (!(list instanceof LoroMovableList)) throw new Error('Missing list');
  const item = list.insertContainer(0, new LoroMap());
  item.set('type', 'listitem');
  item.setContainer('$', new LoroMap()).set('id', 'item');
  let parent = item;
  const wrapped: LoroMap[] = [];
  for (const type of replayWrappersFor(scenario, index)) {
    parent = parent
      .setContainer('children', new LoroMovableList())
      .insertContainer(0, new LoroMap());
    parent.set('type', type);
    parent.setContainer('$', new LoroMap()).set('id', type);
    if (type === 'comment-mark') {
      parent.setContainer('ids', new LoroList()).insert(0, 'comment-1');
    } else {
      parent.set('url', 'https://example.com/before');
    }
    wrapped.push(parent);
  }
  const leaf = parent
    .setContainer('children', new LoroMovableList())
    .insertContainer(0, new LoroMap());
  leaf.set('type', 'text');
  leaf.setContainer('$', new LoroMap()).set('id', 'leaf');
  const text = leaf.setContainer('text', new LoroText());
  text.insert(0, value);
  return { leaf, text, wrapped };
}

function applyMoverReplayScenario(
  mover: LoroDoc,
  target: ReturnType<typeof addReplayItem>,
  scenario: string
) {
  if (scenario === 'changed format') target.leaf.set('format', 1);
  if (scenario === 'changed link URL') {
    target.wrapped[0].set('url', 'https://example.com/after');
  }
  if (scenario === 'changed comment IDs') {
    const ids = target.wrapped[0].get('ids');
    if (!(ids instanceof LoroList)) throw new Error('Missing comment IDs');
    ids.delete(0, 1);
    ids.insert(0, 'comment-2');
  }
  if (scenario === 'changed wrapper ID') {
    const data = target.wrapped[0].get('$');
    if (!(data instanceof LoroMap)) throw new Error('Missing wrapper ID');
    data.set('id', 'other-link');
  }
  if (scenario === 'changed wrapper type') {
    target.wrapped[0].set('type', 'autolink');
  }
  mover.commit();
  if (scenario === 'edited then reverted') {
    target.text.insert(0, 'x');
    mover.commit();
    target.text.delete(0, 1);
    mover.commit();
  }
  if (scenario === 'third writer') {
    const third = mover.fork();
    third.getText(target.text.id).insert(0, 'x');
    third.commit();
    mover.import(third.export({ mode: 'update' }));
    third.free();
  }
}

function applyAuthorReplayScenario(options: {
  author: LoroDoc;
  targetTextId: ReturnType<typeof addReplayItem>['text']['id'];
  scenario: string;
  stop: () => void;
  setCanEdit: (value: boolean) => void;
  setCurrent: (value: boolean) => void;
}) {
  const { author, targetTextId, scenario, stop, setCanEdit, setCurrent } =
    options;
  if (scenario === 'edited after import') {
    author.getText(targetTextId).insert(0, 'x');
    author.commit();
  }
  if (scenario === 'revoked') setCanEdit(false);
  if (scenario === 'replaced session') setCurrent(false);
  if (scenario === 'dismissed session') stop();
  if (scenario === 'detached') author.detach();
  if (scenario === 'checkout before replay') author.checkout([]);
  if (scenario === 'checkout and return before replay') {
    author.checkout([]);
    author.attach();
  }
}

describe('replaying a local insertion in a moved list item', () => {
  it.each([
    'move',
    'shallow snapshot',
    'move twice',
    'undo replay',
    'revoked',
    'detached',
    'same parent',
    'changed target',
    'edited after import',
    'edited then reverted',
    'duplicate id',
    'changed format',
    'local replacement',
    'third writer',
    'dismissed session',
    'checkout before replay',
    'checkout and return before replay',
    'replaced session',
    'link',
    'autolink',
    'comment-mark',
    'nested inline',
    'changed link URL',
    'changed comment IDs',
    'changed wrapper ID',
    'changed wrapper type',
    'removed wrapper',
  ])('checks both histories and the live session for %s', async (scenario) => {
    let author = new LoroDoc();
    const lists = author
      .getMap('root')
      .setContainer('children', new LoroMovableList());
    addReplayList(lists, 'left');
    addReplayList(lists, 'right');
    let { text } = addReplayItem(author, 0, 'A😀Z', scenario);
    if (scenario === 'duplicate id')
      addReplayItem(author, 0, 'unrelated', scenario);
    author.commit();
    if (scenario === 'shallow snapshot') {
      // What the sync service sends when a document opens.
      const opened = new LoroDoc();
      opened.import(
        author.export({
          mode: 'shallow-snapshot',
          frontiers: author.oplogFrontiers(),
        })
      );
      text = opened.getText(text.id);
      author.free();
      author = opened;
    }
    const mover = author.fork();
    const notices: RecoveredListEdit[] = [];
    let canEdit = true;
    let current = true;
    const history: ListEditHistory = new Map();
    const undo =
      scenario === 'undo replay'
        ? new UndoManager(author, { mergeInterval: 0 })
        : undefined;
    const stop = observeListEdits(
      author,
      (entries) => notices.push(...entries),
      () => canEdit,
      { history, isCurrent: () => current }
    );
    cleanups.push(() => {
      stop();
      undo?.free();
      author.free();
      mover.free();
    });

    if (scenario === 'local replacement') text.delete(3, 1);
    text.insert(3, 'мир');
    author.commit({ origin: 'to-loro' });
    await Promise.resolve();
    const left = mover.getByPath('root/children/0/children');
    if (!(left instanceof LoroMovableList)) throw new Error('Missing old path');
    left.delete(0, left.length);
    let target = addReplayItem(
      mover,
      scenario === 'same parent' ? 0 : 1,
      scenario === 'changed target' ? 'new' : 'A😀Z',
      scenario
    );
    applyMoverReplayScenario(mover, target, scenario);
    const packet = mover.export({ mode: 'update' });
    author.import(packet);
    author.import(packet);
    applyAuthorReplayScenario({
      author,
      targetTextId: target.text.id,
      scenario,
      stop,
      setCanEdit: (value) => {
        canEdit = value;
      },
      setCurrent: (value) => {
        current = value;
      },
    });
    let imported = author.frontiers();
    await Promise.resolve();
    await Promise.resolve();

    let historySizeAfterUndo = 0;
    if (undo) {
      undo.undo();
      undo.undo();
      await Promise.resolve();
      imported = author.frontiers();
      historySizeAfterUndo = history.size;
    }
    expect(historySizeAfterUndo).toBe(0);

    if (scenario === 'move twice') {
      const moved = mover.getByPath('root/children/1/children');
      if (!(moved instanceof LoroMovableList))
        throw new Error('Missing moved path');
      moved.delete(0, moved.length);
      target = addReplayItem(mover, 0, 'A😀Z', scenario);
      mover.commit();
      author.import(mover.export({ mode: 'update' }));
      imported = author.frontiers();
      await Promise.resolve();
      await Promise.resolve();
    }

    const replays = [
      'move',
      'shallow snapshot',
      'move twice',
      'link',
      'autolink',
      'comment-mark',
      'nested inline',
    ].includes(scenario);
    const visible = author.getText(target.text.id).toString();
    const expectedByScenario: Record<string, string> = {
      'edited after import': 'xA😀Z',
      'checkout before replay': '',
    };
    const expected = replays
      ? 'A😀мирZ'
      : (expectedByScenario[scenario] ?? target.text.toString());
    expect(visible).toBe(expected);
    expect(author.cmpFrontiers(author.frontiers(), imported)).toBe(
      replays ? 1 : 0
    );
    const silentNonReplayScenarios = new Set([
      'undo replay',
      'dismissed session',
      'replaced session',
      'checkout before replay',
      'checkout and return before replay',
    ]);
    const manual = !replays && !silentNonReplayScenarios.has(scenario);
    expect(notices).toEqual(
      manual
        ? [{ local: text.toString(), incoming: target.text.toString() }]
        : []
    );
  });
});

describe('independent workspace record writes', () => {
  it.each([
    {
      label: 'head rename',
      names: ['A', 'B'],
      renamed: 'A',
      edited: 'B',
      removed: '',
      equal: false,
      boundary: false,
      order: ['X', 'B'],
    },
    {
      label: 'middle rename',
      names: ['A', 'B', 'C'],
      renamed: 'B',
      edited: 'C',
      removed: '',
      equal: false,
      boundary: false,
      order: ['A', 'X', 'C'],
    },
    {
      label: 'delete and rename',
      names: ['A', 'B', 'C', 'D'],
      renamed: 'C',
      edited: 'D',
      removed: 'A',
      equal: false,
      boundary: false,
      order: ['B', 'X', 'D'],
    },
    {
      label: 'head rename at a concurrent rank',
      names: ['A', 'B'],
      renamed: 'A',
      edited: 'B',
      removed: '',
      equal: true,
      boundary: false,
      order: ['X', 'B'],
    },
    {
      label: 'middle rename at a concurrent rank',
      names: ['A', 'B', 'C'],
      renamed: 'B',
      edited: 'C',
      removed: '',
      equal: true,
      boundary: false,
      order: ['A', 'C', 'X'],
    },
    {
      label: 'append at the integer boundary',
      names: ['A', 'B'],
      renamed: '',
      edited: 'B',
      removed: '',
      equal: false,
      boundary: true,
      order: ['A', 'B', 'X'],
    },
  ])(
    'preserves a concurrent $edited value during $label',
    ({ names, renamed, edited, removed, equal, boundary, order }) => {
      const base = new LoroDoc();
      cleanups.push(() => base.free());
      type Field = { name: string; type: 'text'; value: string };
      function write(doc: LoroDoc, fields: Field[]) {
        const editor = createEditor({
          onError: (error) => {
            throw error;
          },
        });
        editor.update(() => $getRoot().append($createParagraphNode()), {
          discrete: true,
        });
        const snapshot = editor.getEditorState().toJSON();
        const before = doc.getMap('fields').toJSON();
        snapshot.root.$ = before;
        editor.setEditorState(editor.parseEditorState(snapshot));
        editor.update(
          () =>
            $writeRecords(
              $getRoot(),
              'blockField',
              fields,
              (field) => field.name
            ),
          { discrete: true }
        );
        const after = editor.getEditorState().toJSON().root.$ ?? {};
        for (const key of new Set([
          ...Object.keys(before),
          ...Object.keys(after),
        ])) {
          if (before[key] === after[key]) continue;
          const value = after[key];
          if (typeof value === 'string') doc.getMap('fields').set(key, value);
          else if (value === undefined) doc.getMap('fields').delete(key);
          else throw new Error('Invalid record value');
        }
        doc.commit();
      }
      const fields = names.map(
        (name): Field => ({ name, type: 'text', value: 'old ' + name })
      );
      if (equal) {
        // Real concurrent additions allocate the same rank independently.
        const peers = fields.map(() => base.fork());
        cleanups.push(...peers.map((peer) => () => peer.free()));
        peers.forEach((peer, index) => write(peer, [fields[index]]));
        for (const peer of peers) base.import(peer.export({ mode: 'update' }));
      } else write(base, fields);
      if (boundary) {
        const key = 'blockField-' + encodeURIComponent(JSON.stringify(edited));
        const raw = base.getMap('fields').get(key);
        if (typeof raw !== 'string') throw new Error('Missing imported field');
        const [, value] = JSON.parse(raw);
        base
          .getMap('fields')
          .set(key, JSON.stringify([Number.MAX_SAFE_INTEGER, value]));
        base.commit();
      }
      const rename = base.fork();
      const edit = base.fork();
      cleanups.push(
        () => rename.free(),
        () => edit.free()
      );
      rename.setPeerId('2');
      edit.setPeerId('1');
      const changedFields = fields
        .filter((field) => field.name !== removed)
        .map((field) =>
          field.name === renamed ? { ...field, name: 'X' } : field
        );
      if (!renamed)
        changedFields.push({ name: 'X', type: 'text', value: 'new X' });
      write(rename, changedFields);
      write(
        edit,
        fields.map((field) =>
          field.name === edited ? { ...field, value: 'peer edit' } : field
        )
      );
      const packet = rename.export({ mode: 'update' });
      rename.import(edit.export({ mode: 'update' }));
      edit.import(packet);
      const expected = order.map((name) => {
        const field = changedFields.find((field) => field.name === name);
        if (!field) throw new Error('Missing expected field');
        return { ...field, value: name === edited ? 'peer edit' : field.value };
      });
      expect(
        readRecords(rename.getMap('fields').toJSON(), 'blockField')
      ).toEqual(expected);
      expect(readRecords(edit.getMap('fields').toJSON(), 'blockField')).toEqual(
        expected
      );
    }
  );
});
