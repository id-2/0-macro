import 'fake-indexeddb/auto';
import {
  DRAFT_THREAD_ID,
  type MessageCommentOperations,
} from '@core/comments/commentType';
import { FLUSH_COLLABORATION_COMMAND } from '@core/component/LexicalMarkdown/collaboration/flush';
import {
  LexicalWrapperContext,
  type LexicalWrapperWithMapping,
} from '@core/component/LexicalMarkdown/context/LexicalWrapperContext';
import type { PluginManager } from '@core/component/LexicalMarkdown/plugins';
import {
  COMMENT_ON_BLOCK_COMMAND,
  CREATE_DRAFT_COMMENT_COMMAND,
} from '@core/component/LexicalMarkdown/plugins/comments/commentPlugin';
import { LoroManager } from '@rox-one/collaboration/collab/manager';
import { createNoopLiveSyncSource } from '@rox-one/collaboration/collab/source';
import {
  $createCommentNode,
  $getId,
  $setId,
  $updateAllNodeIds,
  COLLABORATION_TAG,
  CommentNode,
  peerIdPlugin,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { markdownToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import type { MessageListItem } from '@service-storage/messages';
import { cleanup, render } from '@solidjs/testing-library';
import {
  $createParagraphNode,
  $createRangeSelection,
  $createTextNode,
  $getRoot,
  $setSelection,
  COMMAND_PRIORITY_NORMAL,
  createEditor,
  type LexicalEditor,
  type ParagraphNode,
} from 'lexical';
import { batch, createSignal, onCleanup, onMount } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BLOCK_MOVE_COMMAND } from '../component/block-move-command';
import { createMarkdownDocumentState } from '../context/markdown-document-state';
import { MessageCommentsProvider } from './MessageCommentsProvider';
import { useCreateMessageComment } from './messageCommentOperations';

const mocks = vi.hoisted(() => ({
  state: undefined as
    | ReturnType<typeof createMarkdownDocumentState>
    | undefined,
  threads: (): MessageListItem[] => [],
  rootId: (): string | null => 'root',
  navigationCount: (): number => 0,
  post: vi.fn(),
  place: vi.fn(),
  toastFailure: vi.fn(),
  postBlock: vi.fn(),
  patchThread: vi.fn(),
  threadUpdated: (_parent: object, _state: object): void => {},
  canEdit: (): boolean => false,
  newMessageId: (): string => 'block-root',
  publish: vi.fn().mockResolvedValue(true),
  removePublished: vi.fn().mockResolvedValue(true),
}));

vi.mock('./publishCommentMark', () => ({
  publishCommentMark: (...args: unknown[]) => mocks.publish(...args),
  removePublishedCommentMark: (...args: unknown[]) =>
    mocks.removePublished(...args),
}));
vi.mock('@core/component/LexicalMarkdown/component/core/Highlights', () => ({
  LocationHighlight: () => null,
}));

vi.mock('@app/lib/analytics/analytics-context', () => ({
  useAnalytics: () => ({ track: vi.fn() }),
}));
vi.mock('@queries/messages/posted-comment', () => ({
  hasPostedComment: async () => false,
}));
vi.mock('./messageCommentsResource', () => ({
  useCreateMarkedMessageResource: () => mocks.post,
  useCreateMessageReplyResource: () => mocks.post,
  useCreateBlockMessageResource: () => mocks.postBlock,
}));
vi.mock('../context/markdown-document-context', () => ({
  useMarkdownDocument: () => ({
    documentId: () => 'document',
    documentSource: () => ({
      type: 'sync',
      source: createNoopLiveSyncSource('document'),
    }),
    state: mocks.state,
    permissions: { canEdit: () => mocks.canEdit(), canComment: () => true },
  }),
}));
vi.mock('@core/context/user', () => ({
  useUserId: () => () => 'macro|reader@example.com',
}));
vi.mock('@core/component/LexicalMarkdown/plugins', () => ({
  autoRegister: (...disposers: (() => void)[]) => disposers.forEach(onCleanup),
}));
vi.mock('@core/component/ParamsProvider', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useParamNavigationCount: () => () => mocks.navigationCount(),
}));
vi.mock('@queries/messages/document-messages', () => ({
  useMessageRootsQuery: () => ({
    isSuccess: true,
    get data() {
      return mocks.threads();
    },
  }),
  useMessageLink: (_parent: unknown, target: () => string | undefined) => ({
    messageId: target,
    rootId: () => mocks.rootId(),
  }),
}));
vi.mock('@queries/messages/mutations', () => ({
  newMessageId: () => mocks.newMessageId(),
  usePatchThreadMutation: () => ({
    mutate: mocks.patchThread,
    mutateAsync: mocks.patchThread,
  }),
}));
vi.mock('@queries/messages/marked-discussions', () => ({
  returnDiscussionToMark: (...args: unknown[]) => mocks.place(...args),
}));
vi.mock('@core/component/Toast/Toast', () => ({
  toast: { failure: mocks.toastFailure },
}));
vi.mock('@queries/messages/sync', () => ({
  onThreadStateUpdated: (listener: typeof mocks.threadUpdated) => {
    mocks.threadUpdated = listener;
    return () => {};
  },
}));

const thread: MessageListItem = {
  id: 'root',
  parent: { type: 'document', id: 'document' },
  sender_id: 'macro|reader@example.com',
  content: 'Root comment',
  mentions: [],
  attachments: [],
  reactions: [],
  created_at: '2026-09-29T00:00:00Z',
  updated_at: '2026-09-29T00:00:00Z',
  state: {
    root_id: 'root',
    user_id: 'macro|reader@example.com',
    resolved: false,
    created_at: '2026-09-29T00:00:00Z',
    updated_at: '2026-09-29T00:00:00Z',
    anchor: { type: 'markdown', mark_id: 'mark' },
  },
  thread: { reply_count: 1, preview: [], latest_reply_at: null },
};

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  mocks.publish.mockReset().mockResolvedValue(true);
  mocks.removePublished.mockReset().mockResolvedValue(true);
  mocks.post.mockReset();
  mocks.place.mockReset();
  mocks.toastFailure.mockReset();
  mocks.postBlock.mockReset();
  mocks.patchThread.mockReset();
  mocks.canEdit = () => false;
  mocks.newMessageId = () => 'block-root';
});

function setup(lateEditor = false) {
  const manager: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'document',
  });
  const state = createMarkdownDocumentState();
  mocks.state = state;
  const [threads, setThreads] = createSignal<MessageListItem[]>([]);
  const [rootId, setRootId] = createSignal<string | null>(null);
  const [navigationCount, setNavigationCount] = createSignal(0);
  const [activeComment, setActiveComment] = createSignal<string | undefined>(
    'reply',
    { equals: false }
  );
  mocks.threads = threads;
  mocks.rootId = rootId;
  mocks.navigationCount = navigationCount;
  const scroll = vi.fn();
  Element.prototype.scrollIntoView = scroll;
  const editor = createEditor({
    namespace: 'comment-link',
    nodes: [CommentNode],
    onError: (error) => {
      throw error;
    },
  });
  const wrapper: LexicalWrapperWithMapping = {
    type: 'markdown',
    owner: null,
    editor,
    cleanup: () => {},
    isInteractable: () => true,
    mapping: { idToNodeKeyMap: new Map(), nodeKeyToIdMap: new Map() },
    plugins: {
      use: (plugin: (editor: LexicalEditor) => () => void) =>
        onCleanup(plugin(editor)),
    } as unknown as PluginManager,
  };
  if (!lateEditor) state.editor.setMd('editor', editor);
  let post!: MessageCommentOperations['createComment'];
  function Posting() {
    post = useCreateMessageComment();
    return null;
  }
  render(() => (
    <LexicalWrapperContext.Provider value={wrapper}>
      <div
        ref={(el) => {
          onCleanup(
            peerIdPlugin({ peerId: () => '1', nodes: [CommentNode] })(editor)
          );
          onCleanup(
            editor.registerCommand(
              FLUSH_COLLABORATION_COMMAND,
              (done) => {
                done(true);
                return true;
              },
              COMMAND_PRIORITY_NORMAL
            )
          );
          onMount(() => editor.setRootElement(el));
          onCleanup(() => editor.setRootElement(null));
        }}
      />
      <Posting />
      <MessageCommentsProvider
        activeComment={activeComment}
        loroManager={manager}
      />
    </LexicalWrapperContext.Provider>
  ));
  if (lateEditor) state.editor.setMd('editor', editor);
  return {
    editor,
    state,
    post: (input: Parameters<typeof post>[0]) => post(input),
    synchronize: async () => {
      editor.update(() => $updateAllNodeIds(wrapper.mapping), {
        discrete: true,
      });
      if (!manager.initialized) {
        const snapshot = await markdownToLoroSnapshot('Initial text');
        if (!snapshot) throw new Error('Missing snapshot');
        await manager.initializeFromSnapshot(snapshot);
      }
      await manager.syncToLoro({ ...editor.getEditorState().toJSON() });
    },
    setThreads,
    scroll,
    loadComments: () =>
      batch(() => {
        setRootId('root');
        setThreads([thread]);
      }),
    loadMarks: () =>
      editor.update(
        () => {
          const mark = $createCommentNode({ ids: ['mark'], isDraft: false });
          mark.append($createTextNode('Commented text'));
          $getRoot().append($createParagraphNode().append(mark));
        },
        { discrete: true }
      ),
    finishLoading: () => state.editor.setMd('locationReady', true),
    detachEditor: () => {
      const root = editor.getRootElement()!;
      const parent = root.parentElement!;
      root.remove();
      return () => parent.append(root);
    },
    navigateAgain: () =>
      batch(() => {
        setNavigationCount((count) => count + 1);
        setActiveComment('reply');
      }),
  };
}

describe('inline comment link navigation', () => {
  it('keeps the draft and posts no message when its anchor is not acknowledged', async () => {
    const f = setup();
    f.editor.update(
      () => {
        const text = $createTextNode('Selected passage');
        $getRoot().append($createParagraphNode().append(text));
        text.select(0, 8);
      },
      { discrete: true }
    );
    await f.synchronize();
    f.editor.update(
      () => {
        f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined);
      },
      { discrete: true }
    );
    const anchorId = f.state.comments.threads[DRAFT_THREAD_ID]!.anchorId;
    mocks.publish.mockResolvedValueOnce(false);
    expect(
      await f.post({ threadId: DRAFT_THREAD_ID, content: 'Keep this comment' })
    ).toBeNull();
    expect(mocks.post).not.toHaveBeenCalled();
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(anchorId);
  });

  it('does not post or clear a newer draft when an abandoned publication finishes', async () => {
    const f = setup();
    f.editor.update(
      () => {
        const text = $createTextNode('First and second');
        $getRoot().append($createParagraphNode().append(text));
        text.select(0, 5);
      },
      { discrete: true }
    );
    await f.synchronize();
    f.editor.update(
      () => {
        f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined);
      },
      { discrete: true }
    );
    const firstId = f.state.comments.threads[DRAFT_THREAD_ID]!.anchorId;
    let finish!: (accepted: boolean) => void;
    let started!: () => void;
    const publicationStarted = new Promise<void>((resolve) => {
      started = resolve;
    });
    const publication = new Promise<boolean>((resolve) => {
      finish = resolve;
    });
    mocks.publish.mockImplementationOnce(() => {
      started();
      return publication;
    });
    const firstPost = f.post({
      threadId: DRAFT_THREAD_ID,
      content: 'First comment',
    });
    await publicationStarted;
    f.state.setCommentState('activeCommentThread', null);
    f.editor.update(
      () => {
        $getRoot().getAllTextNodes()[0].select(10, 16);
        f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined);
      },
      { discrete: true }
    );
    const secondId = f.state.comments.threads[DRAFT_THREAD_ID]!.anchorId;
    expect(secondId).not.toBe(firstId);
    finish(true);
    expect(await firstPost).toBeNull();
    expect(mocks.post).not.toHaveBeenCalled();
    expect(mocks.removePublished).toHaveBeenCalledWith(
      expect.objectContaining({ markId: firstId })
    );
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(secondId);
  });

  it.each([false, true])(
    'handles cancellation after message failure, outcome uncertain: %s',
    async (uncertain) => {
      const f = setup();
      f.editor.update(
        () => {
          const text = $createTextNode('Selected passage');
          $getRoot().append($createParagraphNode().append(text));
          text.select(0, 8);
        },
        { discrete: true }
      );
      await f.synchronize();
      f.editor.update(
        () => {
          f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined);
        },
        { discrete: true }
      );
      const anchorId = f.state.comments.threads[DRAFT_THREAD_ID]!.anchorId;
      if (uncertain)
        mocks.post.mockRejectedValueOnce(new Error('response lost'));
      else mocks.post.mockResolvedValueOnce(null);
      const post = f.post({
        threadId: DRAFT_THREAD_ID,
        content: 'Unsent message',
      });
      if (uncertain) {
        await expect(post).rejects.toThrow('response lost');
        f.state.setCommentState('activeCommentThread', null);
        expect(mocks.removePublished).not.toHaveBeenCalled();
        return;
      }
      expect(await post).toBeNull();
      let finishRemoval!: () => void;
      const removed = new Promise<void>((resolve) => {
        finishRemoval = resolve;
      });
      mocks.removePublished.mockImplementationOnce(async () => {
        finishRemoval();
        return true;
      });
      f.state.setCommentState('activeCommentThread', null);
      await removed;
      expect(mocks.removePublished).toHaveBeenCalledWith(
        expect.objectContaining({ markId: anchorId })
      );
    }
  );

  it.each([false, true])(
    'opens another comment after posting, metadata first: %s',
    async (metadataFirst) => {
      const f = setup(true);
      f.finishLoading();
      f.editor.update(
        () => {
          $getRoot().append(
            $createParagraphNode().append(
              $createTextNode('A shared directory with useful notes.')
            )
          );
        },
        { discrete: true }
      );
      for (let attempt = 0; attempt < 3; attempt++) {
        await f.synchronize();
        f.editor.update(
          () => {
            const text = $getRoot()
              .getAllTextNodes()
              .find((node) => node.getTextContent().includes('shared'))!;
            const start = text.getTextContent().indexOf('shared');
            text.select(start, start + 6);
            expect(
              f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined)
            ).toBe(true);
          },
          { discrete: true }
        );
        expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);
        const anchorId = f.state.comments.threads[DRAFT_THREAD_ID]!.anchorId;
        const posted = {
          ...thread,
          id: `root-${attempt}`,
          state: {
            ...thread.state,
            root_id: `root-${attempt}`,
            anchor: { type: 'markdown' as const, mark_id: anchorId },
          },
        };
        mocks.post.mockImplementationOnce(async () => {
          if (metadataFirst) f.setThreads((previous) => [...previous, posted]);
          return posted;
        });
        await f.post({ threadId: DRAFT_THREAD_ID, content: 'A comment' });
        if (!metadataFirst) f.setThreads((previous) => [...previous, posted]);
        await Promise.resolve();
        expect(f.editor.getRootElement()?.textContent).toBe(
          'A shared directory with useful notes.'
        );
        expect(
          f.editor.getRootElement()?.querySelectorAll('mark.draft')
        ).toHaveLength(0);
        f.state.setCommentState('activeCommentThread', null);
      }
    }
  );
  it('opens a new draft inside an existing comment and preserves that comment on cancellation', async () => {
    const f = setup();
    f.loadMarks();
    f.loadComments();
    f.finishLoading();
    await f.synchronize();
    f.editor.update(
      () => {
        const text = $getRoot().getAllTextNodes()[0];
        text.select(2, 7);
        expect(
          f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined)
        ).toBe(true);
      },
      { discrete: true }
    );
    expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.isNew).toBe(true);
    f.state.setCommentState('activeCommentThread', null);
    await Promise.resolve();
    expect(f.state.comments.threads.root?.anchorId).toBe('mark');
    expect(f.editor.getRootElement()?.textContent).toBe('Commented text');
  });
  it('keeps a draft spanning paragraphs outside the document tree', async () => {
    const f = setup();
    f.editor.update(
      () => {
        const first = $createTextNode('First paragraph');
        const last = $createTextNode('Last paragraph');
        $getRoot().append(
          $createParagraphNode().append(first),
          $createParagraphNode().append(last)
        );
        const selection = $createRangeSelection();
        selection.anchor.set(first.getKey(), 0, 'text');
        selection.focus.set(last.getKey(), 4, 'text');
        $setSelection(selection);
      },
      { discrete: true }
    );
    await f.synchronize();
    f.editor.update(
      () => {
        f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined);
      },
      { discrete: true }
    );
    const draft = f.state.comments.threads[DRAFT_THREAD_ID];
    expect(draft?.isNew).toBe(true);
    expect(
      Object.values(f.state.comments.marks[draft!.anchorId]!.markNodes).filter(
        Boolean
      )
    ).toHaveLength(1);
    expect(f.state.comments.marks[draft!.anchorId]!.publication?.text()).toBe(
      'First paragraph\nLast'
    );
    expect(f.editor.getRootElement()?.querySelectorAll('mark')).toHaveLength(0);
  });

  it.each([false, true])(
    'opens and cancels a draft (editor published after mounting: %s)',
    async (lateEditor) => {
      const f = setup(lateEditor);
      f.editor.update(
        () => {
          const text = $createTextNode('Text to comment on');
          $getRoot().append($createParagraphNode().append(text));
          text.select(0, 4);
        },
        { discrete: true }
      );
      await f.synchronize();
      f.editor.update(
        () => {
          expect(
            f.editor.dispatchCommand(CREATE_DRAFT_COMMENT_COMMAND, undefined)
          ).toBe(true);
        },
        { discrete: true }
      );
      expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);
      expect(f.state.comments.threads[DRAFT_THREAD_ID]?.isNew).toBe(true);
      expect(f.editor.getRootElement()?.querySelectorAll('mark')).toHaveLength(
        0
      );
      f.state.setCommentState('activeCommentThread', null);
      await Promise.resolve();
      expect(f.editor.getRootElement()?.querySelectorAll('mark')).toHaveLength(
        0
      );
    }
  );
  it('waits for editor initialization even when comments and marks arrive first', () => {
    const f = setup();
    f.loadComments();
    f.loadMarks();
    expect(f.state.comments.commentMarksInitialized).toBe(true);
    expect(f.scroll).not.toHaveBeenCalled();
    expect(f.state.comments.activeCommentThread).toBeNull();

    f.finishLoading();
    expect(f.scroll).toHaveBeenCalledOnce();
    expect(f.state.comments.activeCommentThread).toBe('root');
    expect(f.state.comments.highlightedCommentId).toBe('reply');
  });

  it('waits for comment data when the editor loads first', () => {
    const f = setup();
    f.loadMarks();
    f.finishLoading();
    expect(f.scroll).not.toHaveBeenCalled();
    f.loadComments();
    expect(f.scroll).toHaveBeenCalledOnce();
    expect(f.state.comments.highlightedCommentId).toBe('reply');
  });

  it('does not steal focus after handling a link, but allows another click', () => {
    const f = setup();
    f.loadComments();
    f.loadMarks();
    f.finishLoading();
    f.state.setCommentState('activeCommentThread', null);
    f.state.setCommentState('highlightedCommentId', null);
    f.loadComments();
    expect(f.scroll).toHaveBeenCalledOnce();
    expect(f.state.comments.highlightedCommentId).toBeNull();

    f.navigateAgain();
    expect(f.scroll).toHaveBeenCalledTimes(2);
    expect(f.state.comments.highlightedCommentId).toBe('reply');
  });

  it('keeps the navigation pending while the editor is detached', () => {
    const callbacks = new Set<() => void>();
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(private callback: () => void) {}
        observe() {
          callbacks.add(this.callback);
        }
        disconnect() {
          callbacks.delete(this.callback);
        }
      }
    );
    const f = setup();
    const reattach = f.detachEditor();
    f.loadComments();
    f.loadMarks();
    f.finishLoading();
    expect(f.scroll).not.toHaveBeenCalled();

    reattach();
    for (const callback of callbacks) callback();
    expect(f.scroll).toHaveBeenCalledOnce();
    expect(f.state.comments.activeCommentThread).toBe('root');
    expect(f.state.comments.highlightedCommentId).toBe('reply');
    expect(callbacks.size).toBe(0);
  });
});

describe('a comment whose text is deleted', () => {
  const markedText = 'Commented text';
  const anchored: MessageListItem = {
    ...thread,
    state: {
      ...thread.state,
      anchor: { type: 'markdown', mark_id: 'mark', marked_text: markedText },
    },
  };
  const detachedThread: MessageListItem = {
    ...thread,
    state: { ...thread.state, anchor: null, detached_text: markedText },
  };

  function commented() {
    mocks.canEdit = () => true;
    const f = setup();
    f.loadMarks();
    f.setThreads([anchored]);
    return {
      ...f,
      deleteText: () =>
        f.editor.update(() => $getRoot().clear(), { discrete: true }),
      restoreText: f.loadMarks,
    };
  }

  /** Lets every mocked answer run its continuations. */
  async function settle() {
    for (let turn = 0; turn < 20; turn++) await Promise.resolve();
  }

  it('returns to the text when undo brings the text back', async () => {
    const f = commented();
    let answer!: () => void;
    mocks.patchThread.mockReturnValue(
      new Promise<void>((resolve) => {
        answer = resolve;
      })
    );
    mocks.place.mockResolvedValue('placed');

    f.deleteText();
    expect(mocks.patchThread).toHaveBeenCalledExactlyOnceWith({
      parent: { type: 'document', id: 'document' },
      rootId: 'root',
      patch: { detach_anchor: true },
    });
    f.restoreText();
    await Promise.resolve();
    // The server must see the detach first, or it would undo the reattach.
    expect(mocks.place).not.toHaveBeenCalled();
    f.setThreads([detachedThread]);
    answer();

    await vi.waitFor(() => expect(mocks.place).toHaveBeenCalledOnce());
    expect(mocks.place.mock.calls[0].slice(0, 2)).toEqual([
      { rootId: 'root', place: { markId: 'mark', markedText } },
      'document',
    ]);
    expect(mocks.toastFailure).not.toHaveBeenCalled();
  });

  it('stays detached while the text is gone', async () => {
    const f = commented();
    mocks.patchThread.mockResolvedValue(undefined);
    f.deleteText();
    f.restoreText();
    f.deleteText();
    await settle();
    expect(mocks.place).not.toHaveBeenCalled();
  });

  it('leaves the text again when redo deletes it while it returns', async () => {
    const f = commented();
    let detached!: () => void;
    let placed!: (outcome: 'placed') => void;
    mocks.patchThread
      .mockReturnValueOnce(
        new Promise<void>((resolve) => {
          detached = resolve;
        })
      )
      .mockResolvedValue(undefined);
    mocks.place.mockReturnValue(
      new Promise<'placed'>((resolve) => {
        placed = resolve;
      })
    );
    f.deleteText();
    f.restoreText();
    f.setThreads([detachedThread]);
    detached();
    await vi.waitFor(() => expect(mocks.place).toHaveBeenCalledOnce());
    f.deleteText();
    expect(mocks.patchThread).toHaveBeenCalledOnce();
    placed('placed');
    await vi.waitFor(() => expect(mocks.patchThread).toHaveBeenCalledTimes(2));
  });

  it('waits for a block move that takes the text away while it returns', async () => {
    const f = commented();
    mocks.patchThread.mockResolvedValue(undefined);
    let placed!: (outcome: 'placed') => void;
    mocks.place.mockReturnValue(
      new Promise<'placed'>((resolve) => {
        placed = resolve;
      })
    );
    f.deleteText();
    f.setThreads([detachedThread]);
    f.restoreText();
    await vi.waitFor(() => expect(mocks.place).toHaveBeenCalledOnce());
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'started');
    f.deleteText();
    placed('placed');
    await settle();
    f.setThreads([anchored]);
    expect(mocks.patchThread).toHaveBeenCalledOnce();
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');
    expect(mocks.patchThread).toHaveBeenCalledTimes(2);
  });

  it('stays quiet when the discussion left the document with its text', async () => {
    const f = commented();
    mocks.patchThread.mockResolvedValue(undefined);
    mocks.place.mockResolvedValue('gone');
    f.deleteText();
    f.setThreads([]);
    f.restoreText();
    await vi.waitFor(() => expect(mocks.place).toHaveBeenCalledOnce());
    await settle();
    expect(mocks.toastFailure).not.toHaveBeenCalled();
  });

  it('is not asked for back once it is known to have left the document', async () => {
    const f = commented();
    mocks.patchThread.mockResolvedValue(undefined);
    f.deleteText();
    mocks.threadUpdated(thread.parent, {
      ...thread.state,
      deleted_at: '2026-09-30T00:00:00Z',
    });
    f.restoreText();
    await settle();
    expect(mocks.place).not.toHaveBeenCalled();
  });

  it('returns even when the answer to the detach was lost', async () => {
    const f = commented();
    mocks.patchThread.mockRejectedValue(new Error('connection lost'));
    mocks.place.mockResolvedValue('placed');
    f.deleteText();
    f.restoreText();
    await vi.waitFor(() => expect(mocks.place).toHaveBeenCalledOnce());
  });

  it('retries a failed return only when the text comes back again', async () => {
    const f = commented();
    mocks.patchThread.mockResolvedValue(undefined);
    mocks.place.mockResolvedValueOnce('failed').mockResolvedValueOnce('placed');
    f.deleteText();
    f.setThreads([detachedThread]);
    f.restoreText();
    await vi.waitFor(() => expect(mocks.toastFailure).toHaveBeenCalledOnce());

    for (const word of [' one', ' two', ' three'])
      f.editor.update(
        () => {
          const [text] = $getRoot().getAllTextNodes();
          text.getParentOrThrow().append($createTextNode(word).setFormat(1));
        },
        { discrete: true }
      );
    await settle();
    expect(mocks.place).toHaveBeenCalledOnce();

    f.deleteText();
    f.restoreText();
    await vi.waitFor(() => expect(mocks.place).toHaveBeenCalledTimes(2));
    expect(mocks.toastFailure).toHaveBeenCalledOnce();
  });
});

describe('text comments in a block that moves away', () => {
  async function setupMoving() {
    mocks.canEdit = () => true;
    const f = setup();
    f.loadMarks();
    await f.synchronize();
    f.loadComments();
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'started');
    f.editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
    });
    expect(mocks.patchThread).not.toHaveBeenCalled();
    return f;
  }

  it('detaches from the text only once the move left it behind', async () => {
    const f = await setupMoving();
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');
    expect(mocks.patchThread).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        rootId: 'root',
        patch: { detach_anchor: true },
      })
    );
  });

  it('is not detached when it moved with the text', async () => {
    const f = await setupMoving();
    // The comment list may still hold it when the move settles.
    mocks.threadUpdated(thread.parent, {
      ...thread.state,
      deleted_at: '2026-09-30T00:00:00Z',
    });
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');
    expect(mocks.patchThread).not.toHaveBeenCalled();
  });

  it('stays on the text when the block comes back', async () => {
    const f = await setupMoving();
    f.loadMarks();
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');
    expect(mocks.patchThread).not.toHaveBeenCalled();
    expect(f.state.comments.marks.mark?.existsOnServer).toBe(true);
  });
});

describe('whole-block comments', () => {
  async function setupBlock() {
    const f = setup();
    f.editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append($createTextNode('A block'))
        );
      },
      { discrete: true }
    );
    await f.synchronize();
    const { key, blockId } = f.editor.getEditorState().read(() => {
      const block = $getRoot().getFirstChildOrThrow();
      return { key: block.getKey(), blockId: $getId(block)! };
    });
    return { ...f, key, blockId };
  }

  const blockThread = (
    blockId: string,
    rootId = 'block-root'
  ): MessageListItem => ({
    ...thread,
    id: rootId,
    state: {
      ...thread.state,
      root_id: rootId,
      anchor: {
        type: 'markdown_block',
        block_id: blockId,
        block_type: 'paragraph',
      },
    },
  });

  const draftOn = (f: Awaited<ReturnType<typeof setupBlock>>, key: string) =>
    f.editor.update(
      () => {
        f.editor.dispatchCommand(COMMENT_ON_BLOCK_COMMAND, key);
      },
      { discrete: true }
    );

  it('drafts a comment on a block, keeps it open, and posts it anchored to the block', async () => {
    const f = await setupBlock();
    f.editor.update(
      () => {
        expect(f.editor.dispatchCommand(COMMENT_ON_BLOCK_COMMAND, f.key)).toBe(
          true
        );
      },
      { discrete: true }
    );
    const markId = `${f.blockId}#block-root`;
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(markId);
    expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);
    expect(f.state.comments.marks[markId]?.markNodes.block).toBe(
      f.editor.getElementByKey(f.key)
    );

    // No caret sits in a block comment: later updates must not close it.
    f.editor.update(
      () => {
        $getRoot()
          .getFirstChildOrThrow<ParagraphNode>()
          .append($createTextNode(' grows'));
      },
      { discrete: true }
    );
    expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);

    // The send shows the discussion optimistically under the draft's id.
    mocks.postBlock.mockImplementationOnce(async () => {
      f.setThreads([blockThread(f.blockId)]);
      return { id: 'block-root' };
    });
    await f.post({ threadId: DRAFT_THREAD_ID, content: 'On the block' });
    expect(mocks.postBlock).toHaveBeenCalledWith(
      { blockId: f.blockId, blockType: 'paragraph', rootId: 'block-root' },
      'On the block',
      undefined,
      undefined
    );
    expect(mocks.post).not.toHaveBeenCalled();
    expect(f.state.comments.activeCommentThread).toBe('block-root');
    expect(f.state.comments.marks[markId]?.existsOnServer).toBe(true);
  });

  it('brings a block draft back when its send fails', async () => {
    const f = await setupBlock();
    draftOn(f, f.key);
    const markId = `${f.blockId}#block-root`;
    mocks.postBlock.mockImplementationOnce(async () => {
      f.setThreads([blockThread(f.blockId)]);
      await Promise.resolve();
      expect(f.state.comments.marks[markId]?.existsOnServer).toBe(true);
      // The failed send rolls the optimistic discussion back.
      f.setThreads([]);
      throw new Error('offline');
    });
    await expect(
      f.post({ threadId: DRAFT_THREAD_ID, content: 'On the block' })
    ).rejects.toThrow('offline');
    expect(f.state.comments.marks[markId]).toMatchObject({
      existsOnServer: false,
      isDraft: true,
    });
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(markId);
    expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);
  });

  it('places a discussion on its block and resolves it when an editor removes the block', async () => {
    mocks.canEdit = () => true;
    const f = await setupBlock();
    f.setThreads([blockThread(f.blockId)]);
    const markId = `${f.blockId}#block-root`;
    expect(f.state.comments.marks[markId]?.markNodes.block).toBe(
      f.editor.getElementByKey(f.key)
    );
    expect(f.state.comments.threads['block-root']?.anchorId).toBe(markId);

    f.editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
    });
    expect(mocks.patchThread).toHaveBeenCalledWith(
      expect.objectContaining({
        rootId: 'block-root',
        patch: { resolved: true },
      })
    );
    expect(f.state.comments.marks[markId]).toBeUndefined();
  });

  it('resolves only the discussions a move left behind, once it settled', async () => {
    mocks.canEdit = () => true;
    const f = await setupBlock();
    const moved = blockThread(f.blockId, 'moved-root');
    f.setThreads([blockThread(f.blockId), moved]);

    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'started');
    f.editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
    });
    expect(mocks.patchThread).not.toHaveBeenCalled();

    // The comment list may still hold it when the move settles.
    mocks.threadUpdated(moved.parent, {
      ...moved.state,
      deleted_at: '2026-09-30T00:00:00Z',
    });
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');
    expect(mocks.patchThread).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({
        rootId: 'block-root',
        patch: { resolved: true },
      })
    );
  });

  it('keeps the discussion and the unsent draft of a block whose move failed', async () => {
    mocks.canEdit = () => true;
    const f = await setupBlock();
    f.setThreads([blockThread(f.blockId, 'posted')]);
    draftOn(f, f.key);
    const draft = f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId;
    if (!draft) throw new Error('no draft');

    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'started');
    f.editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
    });
    f.editor.update(
      () => {
        const block = $createParagraphNode().append($createTextNode('Back'));
        $getRoot().append(block);
        $setId(block, f.blockId);
      },
      { discrete: true }
    );
    await f.synchronize();
    f.editor.dispatchCommand(BLOCK_MOVE_COMMAND, 'settled');

    expect(mocks.patchThread).not.toHaveBeenCalled();
    expect(f.state.comments.marks[draft]).toMatchObject({ isDraft: true });
    expect(f.state.comments.marks[draft]?.markNodes.block).toBe(
      f.editor.getElementByKey(
        f.editor
          .getEditorState()
          .read(() => $getRoot().getLastChildOrThrow().getKey())
      )
    );
  });

  async function setupTwoBlocks() {
    const f = await setupBlock();
    f.editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append($createTextNode('Another block'))
        );
      },
      { discrete: true }
    );
    await f.synchronize();
    const second = f.editor.getEditorState().read(() => {
      const block = $getRoot().getLastChildOrThrow();
      return { key: block.getKey(), blockId: $getId(block)! };
    });
    const ids = ['first', 'second', 'third'];
    mocks.newMessageId = () => ids.shift()!;
    return { ...f, second };
  }

  it('keeps an open draft when Comment is chosen on its block again', async () => {
    const f = await setupTwoBlocks();
    draftOn(f, f.key);
    draftOn(f, f.key);
    expect(Object.keys(f.state.comments.marks)).toEqual([`${f.blockId}#first`]);
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(
      `${f.blockId}#first`
    );
  });

  it('keeps a draft opened while an earlier block comment is still posting', async () => {
    const f = await setupTwoBlocks();
    draftOn(f, f.key);
    let finish!: (value: { id: string }) => void;
    mocks.postBlock.mockImplementationOnce(() => {
      f.setThreads([blockThread(f.blockId, 'first')]);
      return new Promise((resolve) => {
        finish = resolve;
      });
    });
    const posting = f.post({ threadId: DRAFT_THREAD_ID, content: 'First' });

    draftOn(f, f.second.key);
    const newer = `${f.second.blockId}#second`;
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(newer);

    finish({ id: 'first' });
    await posting;
    expect(f.state.comments.marks[`${f.blockId}#first`]?.existsOnServer).toBe(
      true
    );
    expect(f.state.comments.marks[newer]?.isDraft).toBe(true);
    expect(f.state.comments.activeCommentThread).toBe(DRAFT_THREAD_ID);
    expect(f.state.comments.threads[DRAFT_THREAD_ID]?.anchorId).toBe(newer);
  });

  it('drops a draft whose block a collaborator deletes, and posts nothing', async () => {
    const f = await setupBlock();
    draftOn(f, f.key);
    expect(f.state.comments.threads[DRAFT_THREAD_ID]).toBeDefined();

    f.editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
      tag: COLLABORATION_TAG,
    });
    expect(f.state.comments.marks[`${f.blockId}#block-root`]).toBeUndefined();

    await f.post({ threadId: DRAFT_THREAD_ID, content: 'Too late' });
    expect(mocks.postBlock).not.toHaveBeenCalled();
    expect(mocks.post).not.toHaveBeenCalled();
  });

  it('leaves a discussion open when a reader without edit access sees the block go', async () => {
    const f = await setupBlock();
    f.setThreads([blockThread(f.blockId)]);
    f.editor.update(() => $getRoot().getFirstChildOrThrow().remove(), {
      discrete: true,
    });
    expect(mocks.patchThread).not.toHaveBeenCalled();
  });
});
