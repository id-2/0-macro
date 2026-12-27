import { createLoroDoc } from '@rox-one/collaboration/collab/manager';
import {
  $createCommentNode,
  $setId,
  type NodeIdMappings,
  NodeReplacements,
  nodeIdPlugin,
  SupportedNodeTypes,
} from '@rox-one/lexical-core';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
  type LexicalEditor,
} from 'lexical';
import { okAsync } from 'neverthrow';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  moveThread: vi.fn(),
  moveDocumentObject: vi.fn(),
  applyThreadState: vi.fn(),
  invalidateMessageTimeline: vi.fn(),
  pushUpdate: vi.fn(),
}));
vi.mock('@service-storage/messages', () => ({
  entityMessagesClient: { list: mocks.list, moveThread: mocks.moveThread },
}));
vi.mock('@service-storage/client', () => ({
  storageServiceClient: { moveDocumentObject: mocks.moveDocumentObject },
}));
vi.mock('@queries/messages/sync', () => ({
  applyThreadState: mocks.applyThreadState,
}));
vi.mock('@queries/messages/timeline', () => ({
  invalidateMessageTimeline: mocks.invalidateMessageTimeline,
}));
vi.mock('@app/features/block-md/queries/markdown-document', () => ({
  loadMarkdownDocument: async (documentId: string) => {
    const empty = createLoroDoc();
    const snapshot = empty.export({ mode: 'snapshot' });
    empty.free();
    return {
      permissions: { canEdit: true },
      source: { documentId, pushUpdate: mocks.pushUpdate, cleanup: vi.fn() },
      doInitialSync: () => okAsync({ snapshot, awareness: new Uint8Array() }),
    };
  },
}));

import { moveBlockToDocument } from './block-move';

const time = '2026-12-01T00:00:00Z';
const root = (rootId: string, markId: string | null) => ({
  state: {
    root_id: rootId,
    updated_at: time,
    anchor: markId && {
      type: 'markdown',
      mark_id: markId,
      marked_text: `text of ${markId}`,
    },
  },
});

/** A document of paragraphs, each with commented text under the given mark. */
function documentWith(...marks: string[]) {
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
  editor.setRootElement(
    document.body.appendChild(document.createElement('div'))
  );
  editor.update(
    () =>
      $getRoot().append(
        ...marks.map((mark, i) => {
          const block = $createParagraphNode();
          $setId(block, `block-${i}`);
          return block.append(
            $createTextNode('Before '),
            $createCommentNode({ ids: [mark], isDraft: false }).append(
              $createTextNode(`marked ${i}`)
            )
          );
        })
      ),
    { discrete: true }
  );
  return editor;
}

const textOf = (editor: LexicalEditor) =>
  editor.getEditorState().read(() => $getRoot().getTextContent());

const moveFirst = (editor: LexicalEditor) =>
  moveBlockToDocument({
    editor,
    documentId: 'from',
    key: editor
      .getEditorState()
      .read(() => $getRoot().getFirstChildOrThrow().getKey()),
    toDocumentId: 'to',
  });

const from = { type: 'document', id: 'from' };

beforeEach(() => {
  vi.resetAllMocks();
  mocks.pushUpdate.mockResolvedValue(true);
  mocks.moveDocumentObject.mockResolvedValue({ isOk: () => true });
  mocks.moveThread.mockImplementation(async (_, rootId) => ({
    root_id: rootId,
    updated_at: time,
  }));
});

describe('moving a block with discussions', () => {
  it('moves every discussion on the block and no other', async () => {
    mocks.list
      .mockResolvedValueOnce({
        items: [root('other', 'mark-b'), root('whole-document', null)],
        next_cursor: { id: 'next' },
      })
      .mockResolvedValueOnce({ items: [root('mine', 'mark-a')] });

    const outcome = await moveFirst(documentWith('mark-a', 'mark-b'));

    expect(outcome).toBe('moved');
    expect(mocks.moveThread).toHaveBeenCalledExactlyOnceWith(from, 'mine', {
      document_id: 'to',
      mark_id: 'mark-a',
      marked_text: 'text of mark-a',
    });
    // The old document drops it at once and the new one reads it.
    expect(mocks.applyThreadState).toHaveBeenCalledExactlyOnceWith(
      from,
      expect.objectContaining({ root_id: 'mine', deleted_at: time })
    );
    expect(mocks.invalidateMessageTimeline).toHaveBeenCalledWith({
      type: 'document',
      id: 'to',
    });
  });

  it('leaves a discussion that also marks text outside the block', async () => {
    mocks.list.mockResolvedValue({ items: [root('shared', 'mark-a')] });

    const outcome = await moveFirst(documentWith('mark-a', 'mark-a'));

    expect(outcome).toBe('moved');
    expect(mocks.moveThread).not.toHaveBeenCalled();
  });

  it('puts discussions back on the text when the block comes back', async () => {
    mocks.list.mockResolvedValue({ items: [root('mine', 'mark-a')] });
    mocks.pushUpdate.mockResolvedValue(false);
    const editor = documentWith('mark-a', 'mark-b');
    const before = textOf(editor);

    const outcome = await moveFirst(editor);

    expect(outcome).toBe('failed');
    expect(textOf(editor)).toBe(before);
    expect(mocks.moveThread).toHaveBeenCalledExactlyOnceWith(
      from,
      'mine',
      expect.objectContaining({ document_id: 'from', mark_id: 'mark-a' })
    );
    expect(mocks.applyThreadState.mock.calls[0]![1].deleted_at).toBeUndefined();
  });

  it('touches nothing when the discussions cannot be read', async () => {
    mocks.list.mockRejectedValue(new Error('offline'));
    const editor = documentWith('mark-a', 'mark-b');
    const before = textOf(editor);

    expect(await moveFirst(editor)).toBe('failed');

    expect(textOf(editor)).toBe(before);
    expect(mocks.pushUpdate).not.toHaveBeenCalled();
  });

  it('retries once, then says a discussion stayed', async () => {
    mocks.list.mockResolvedValue({ items: [root('mine', 'mark-a')] });
    mocks.moveThread.mockRejectedValue(new Error('offline'));

    expect(await moveFirst(documentWith('mark-a', 'mark-b'))).toBe(
      'discussion-failed'
    );

    expect(mocks.moveThread).toHaveBeenCalledTimes(2);
    expect(mocks.applyThreadState).not.toHaveBeenCalled();
  });
});
