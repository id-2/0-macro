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
  COMMAND_PRIORITY_EDITOR,
  createEditor,
  type LexicalEditor,
} from 'lexical';
import { okAsync } from 'neverthrow';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  moveLink: vi.fn(),
  moveThread: vi.fn(),
  pushUpdate: vi.fn(),
}));
vi.mock('@core/util/fetchWithToken', async (importOriginal) => {
  const { okAsync, errAsync } = await import('neverthrow');
  return {
    ...(await importOriginal<object>()),
    fetchWithToken: async (url: string, init?: RequestInit) => {
      const path = new URL(url).pathname;
      try {
        if (path.includes('/objects/')) return okAsync(await mocks.moveLink());
        const thread = path.match(
          /\/messages\/document\/from\/threads\/(.+)\/move$/
        );
        if (thread)
          return okAsync(
            await mocks.moveThread(thread[1], JSON.parse(String(init?.body)))
          );
        if (path.endsWith('/messages/document/from'))
          return okAsync(await mocks.list());
      } catch {
        return errAsync([{ code: 'NETWORK_ERROR', message: 'offline' }]);
      }
      throw new Error(`Unexpected request: ${path}`);
    },
  };
});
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

import { hasAutomaticReloadHolds } from '@core/util/reloadForNewerBuild';
import { queryClient } from '@queries/client';
import {
  getMessageTimelineQueryKey,
  type MessageTimelineData,
} from '@queries/messages/timeline';
import { moveBlockToDocument } from './block-move';
import { BLOCK_MOVE_COMMAND } from './block-move-command';

const time = '2026-12-01T00:00:00Z';
const threadState = (root_id: string) => ({
  root_id,
  user_id: 'macro|a@example.com',
  created_at: time,
  updated_at: time,
  resolved: false,
});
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

const blockRoot = (rootId: string, blockId: string) => ({
  state: {
    root_id: rootId,
    updated_at: time,
    anchor: { type: 'markdown_block', block_id: blockId },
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

const timeline = (id: string) =>
  getMessageTimelineQueryKey({ type: 'document', id }, null);

/** A cached conversation list, as an open document has. */
function cacheTimeline(id: string, ...rootIds: string[]) {
  queryClient.setQueryData<MessageTimelineData>(timeline(id), {
    pageParams: [null],
    pages: [
      {
        entries: rootIds.map((rootId) => ({
          type: 'message' as const,
          message: {
            id: rootId,
            parent: { type: 'document', id },
            sender_id: 'macro|a@example.com',
            content: 'Comment',
            created_at: time,
            updated_at: time,
            mentions: [],
            attachments: [],
            reactions: [],
            state: threadState(rootId),
            thread: { reply_count: 0, latest_reply_at: null, preview: [] },
          },
        })),
        next_cursor: null,
        previous_cursor: null,
      },
    ],
  });
}

const cachedState = (id: string) => {
  const entry = queryClient.getQueryData<MessageTimelineData>(timeline(id))
    ?.pages[0]?.entries[0];
  return entry?.type === 'message' ? entry.message.state : undefined;
};

beforeEach(() => {
  vi.resetAllMocks();
  queryClient.clear();
  mocks.moveLink.mockResolvedValue({ object: null });
  mocks.pushUpdate.mockResolvedValue(true);
  mocks.moveThread.mockImplementation(async (rootId: string) =>
    threadState(rootId)
  );
});

describe('moving a block with discussions', () => {
  it('moves every discussion on the block and no other', async () => {
    mocks.list
      .mockResolvedValueOnce({
        items: [root('other', 'mark-b'), root('whole-document', null)],
        next_cursor: { id: 'next' },
      })
      .mockResolvedValueOnce({ items: [root('mine', 'mark-a')] });
    cacheTimeline('from', 'mine');
    cacheTimeline('to');

    const outcome = await moveFirst(documentWith('mark-a', 'mark-b'));

    expect(outcome).toBe('moved');
    expect(mocks.moveThread).toHaveBeenCalledExactlyOnceWith('mine', {
      document_id: 'to',
      mark_id: 'mark-a',
      marked_text: 'text of mark-a',
    });
    // The old document drops it at once and the new one reads it.
    expect(cachedState('from')?.deleted_at).toBe(time);
    expect(queryClient.getQueryState(timeline('to'))?.isInvalidated).toBe(true);
  });

  it('moves a discussion on the whole block', async () => {
    mocks.list.mockResolvedValue({
      items: [blockRoot('mine', 'block-0'), blockRoot('other', 'block-1')],
    });
    cacheTimeline('from', 'mine');

    const outcome = await moveFirst(documentWith('mark-a', 'mark-b'));

    expect(outcome).toBe('moved');
    expect(mocks.moveThread).toHaveBeenCalledExactlyOnceWith('mine', {
      document_id: 'to',
      block_id: 'block-0',
    });
    expect(cachedState('from')?.deleted_at).toBe(time);
  });

  it.each([
    { accepted: true, end: 'without the block', blocks: 1 },
    { accepted: false, end: 'with the block back', blocks: 2 },
  ])('settles $end, after its discussions', async ({ accepted, blocks }) => {
    mocks.list.mockResolvedValue({ items: [root('mine', 'mark-a')] });
    mocks.pushUpdate.mockResolvedValue(accepted);
    const editor = documentWith('mark-a', 'mark-b');
    const seen: [string, number, number][] = [];
    editor.registerCommand(
      BLOCK_MOVE_COMMAND,
      (phase) => {
        const moved = mocks.moveThread.mock.calls.length;
        seen.push([phase, $getRoot().getChildrenSize(), moved]);
        return false;
      },
      COMMAND_PRIORITY_EDITOR
    );

    await moveFirst(editor);

    expect(seen).toEqual([
      ['started', 2, 0],
      ['settled', blocks, 1],
    ]);
  });

  it('leaves a discussion on a block that comes back alone', async () => {
    mocks.list.mockResolvedValue({ items: [blockRoot('mine', 'block-0')] });
    mocks.pushUpdate.mockResolvedValue(false);

    expect(await moveFirst(documentWith('mark-a'))).toBe('failed');

    expect(mocks.moveThread).not.toHaveBeenCalled();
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
    cacheTimeline('from', 'mine');
    const editor = documentWith('mark-a', 'mark-b');
    const before = textOf(editor);

    const outcome = await moveFirst(editor);

    expect(outcome).toBe('failed');
    expect(textOf(editor)).toBe(before);
    expect(mocks.moveThread).toHaveBeenCalledExactlyOnceWith(
      'mine',
      expect.objectContaining({ document_id: 'from', mark_id: 'mark-a' })
    );
    expect(cachedState('from')?.deleted_at).toBeUndefined();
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
    cacheTimeline('from', 'mine');

    expect(await moveFirst(documentWith('mark-a', 'mark-b'))).toBe(
      'discussion-failed'
    );

    expect(mocks.moveThread).toHaveBeenCalledTimes(2);
    expect(cachedState('from')?.deleted_at).toBeUndefined();
  });
});

describe('finishing a move', () => {
  beforeEach(() => mocks.list.mockResolvedValue({ items: [] }));

  const leavingAsks = () => {
    const leave = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(leave);
    return leave.defaultPrevented;
  };

  it.each([true, false])(
    'keeps the page while the block is in no document (accepted: %s)',
    async (accepted) => {
      const during: boolean[] = [];
      mocks.pushUpdate.mockImplementation(async () => {
        during.push(leavingAsks(), hasAutomaticReloadHolds());
        return accepted;
      });

      await moveFirst(documentWith('mark-a', 'mark-b'));

      expect(during).toEqual([true, true]);
      expect(leavingAsks()).toBe(false);
      expect(hasAutomaticReloadHolds()).toBe(false);
    }
  );

  it('repeats a permanent link update that failed once', async () => {
    mocks.moveLink.mockRejectedValueOnce(new Error('offline'));

    expect(await moveFirst(documentWith('mark-a', 'mark-b'))).toBe('moved');

    expect(mocks.moveLink).toHaveBeenCalledTimes(2);
  });

  it('says a permanent link stayed after the second failure', async () => {
    mocks.moveLink.mockRejectedValue(new Error('offline'));

    expect(await moveFirst(documentWith('mark-a', 'mark-b'))).toBe(
      'link-failed'
    );

    expect(mocks.moveLink).toHaveBeenCalledTimes(2);
  });
});
