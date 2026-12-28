import { t } from '@app/lib/i18n';
import { URL_PARAMS } from '@block-md/constants';
import {
  type CommentId,
  commentView,
  DRAFT_THREAD_ID,
  isRoot,
  type Reply,
  type Root,
  type ThreadId,
} from '@core/comments/commentType';
import { setDocumentCommenting } from '@core/component/LexicalMarkdown/collaboration/workspace-presence';
import {
  isWrapperWithIds,
  LexicalWrapperContext,
} from '@core/component/LexicalMarkdown/context/LexicalWrapperContext';
import { autoRegister } from '@core/component/LexicalMarkdown/plugins';
import {
  COMMENT_ON_BLOCK_COMMAND,
  commentPlugin,
  DELETE_COMMENT_COMMAND,
  MARK_SELECTED_COMMENT_COMMAND,
  SELECT_BLOCK_COMMENT_COMMAND,
} from '@core/component/LexicalMarkdown/plugins/comments/commentPlugin';
import { useParamNavigationCount } from '@core/component/ParamsProvider';
import { toast } from '@core/component/Toast/Toast';
import { useUserId } from '@core/context/user';
import { createLinkTakeover } from '@core/messages/follow-message-link';
import {
  holdLinkedElement,
  jumpToLinkedElement,
} from '@core/messages/scroll-to-rendered-target';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import { onElementConnect } from '@core/util/onElementConnect';
import {
  useMessageLink,
  useMessageRootsQuery,
} from '@queries/messages/document-messages';
import {
  type PlacedDiscussion,
  returnDiscussionToMark,
} from '@queries/messages/marked-discussions';
import {
  newMessageId,
  usePatchThreadMutation,
} from '@queries/messages/mutations';
import { hasPostedComment } from '@queries/messages/posted-comment';
import { onThreadStateUpdated } from '@queries/messages/sync';
import type { LoroManager } from '@rox-one/collaboration/collab/manager';
import {
  $getId,
  COLLABORATION_TAG,
  type CommentNode,
} from '@rox-one/lexical-core';
import { Telemetry } from '@rox-one/observability';
import type { MessageThread } from '@service-storage/messages';
import {
  $getNodeByKey,
  COMMAND_PRIORITY_EDITOR,
  COMMAND_PRIORITY_LOW,
  SELECTION_CHANGE_COMMAND,
} from 'lexical';
import {
  type Accessor,
  createEffect,
  createMemo,
  on,
  onCleanup,
  untrack,
  useContext,
  type VoidComponent,
} from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { BLOCK_MOVE_COMMAND } from '../component/block-move-command';
import { useMarkdownDocument } from '../context/markdown-document-context';
import {
  anchoredBlockIds,
  blockAnchorOf,
  blockMarkId,
  COMMENT_BLOCK_SELECTED_CLASS,
  isBlockMark,
  threadsOnRemovedBlocks,
} from './blockComments';
import { THREAD_DRAWER_HEIGHT } from './commentLayout';
import { useDeleteNewComments } from './commentOperations';
import type { Mark, ThreadStore } from './commentType';
import { createLocalCommentDraft } from './LocalCommentDraft';

function getHighlightThread(
  highlight: Mark
): { root: Root; replies: Reply[] } | null {
  const thread = highlight.thread;
  if (!thread) return null;

  const comments = thread.comments.map(commentView);
  const rootComment = comments[0];
  if (!rootComment) return null;
  const commentBase = {
    isNew: false,
    threadId: thread.threadId,
    rootId: rootComment.id,
    anchorId: highlight.id,
  };

  const replies: Reply[] = comments.slice(1).map((comment) => ({
    ...commentBase,
    ...comment,
  }));

  const root: Root = {
    ...commentBase,
    ...rootComment,
    children: replies.map((r) => r.id),
    replyCount: thread.replyCount,
    resolved: thread.isResolved,
  };

  return { root, replies };
}

/**
 * Comments read through the shared message API. Marks are bound to threads by
 * their stable mark id; the mark itself stores no thread reference.
 */
export const MessageCommentsProvider: VoidComponent<{
  activeComment?: Accessor<string | undefined>;
  loroManager: LoroManager;
}> = (props) => {
  const {
    documentId: getDocumentId,
    permissions,
    state,
    documentSource,
  } = useMarkdownDocument();
  const { comments: commentState, setCommentState } = state;
  const documentId = getDocumentId();
  const parent = () => ({ type: 'document' as const, id: documentId });
  const target = useMessageLink(parent, () => props.activeComment?.());
  const wrapper = useContext(LexicalWrapperContext);
  if (!isWrapperWithIds(wrapper)) {
    console.error('Cannot use comment plugin without node ids.');
    return null;
  }
  const { plugins, editor } = wrapper;

  const currentPeerId = () => props.loroManager.peerIdStr;

  // The shared comment state now lives on the markdown document context. These
  // shims preserve the legacy store/signal surface this provider reads and
  // writes, backed by that single shared state so the margin renders from it.
  const marks = commentState.marks;
  const setMarks = (...args: unknown[]) =>
    (setCommentState as (...a: unknown[]) => void)('marks', ...args);
  const commentsStore = {
    get get() {
      return commentState.comments;
    },
    set: (...args: unknown[]) =>
      (setCommentState as (...a: unknown[]) => void)('comments', ...args),
  };
  const threadStore = {
    get get() {
      return commentState.threads;
    },
    set: (...args: unknown[]) =>
      (setCommentState as (...a: unknown[]) => void)('threads', ...args),
  };
  const activeCommentThreadSignal = Object.assign(
    () => commentState.activeCommentThread,
    {
      set: (
        v: ThreadId | null | ((prev: ThreadId | null) => ThreadId | null)
      ) =>
        (setCommentState as (...a: unknown[]) => void)(
          'activeCommentThread',
          v
        ),
    }
  );
  const activeMarkIdsSignal = Object.assign(() => commentState.activeMarkIds, {
    set: (v: string[]) => setCommentState('activeMarkIds', v),
  });
  const highlightedCommentThreadsSignal = {
    set: (v: ThreadId[]) => setCommentState('highlightedCommentThreads', v),
  };
  // Keep every mounted mark available for server bindings, including a draft
  // from another peer or an older document version. This changes no document data.
  const [mountedMarks, setMountedMarks] = createStore<
    Record<string, Record<string, HTMLElement | undefined> | undefined>
  >({});
  const messageQuery = useMessageRootsQuery(parent);
  const commentThreadsData = () =>
    messageQuery.isSuccess ? (messageQuery.data ?? []) : [];
  const setCommentsInitialized = (v: boolean) =>
    setCommentState('commentMarksInitialized', v);
  const highlightedId = () => commentState.highlightedCommentId;
  const setHighlightedId = (v: CommentId | null) =>
    setCommentState('highlightedCommentId', v);
  const setActiveMarkIds = activeMarkIdsSignal.set;
  const canEdit = permissions.canEdit;
  const userId = useUserId();
  const patchThread = usePatchThreadMutation();
  // Pending commands, not a comment projection: metadata for an old root may
  // still be loading when its text is removed.
  const removedMarks = new Set<string>();
  // Discussions this session took off deleted text, for when undo or a paste
  // brings the text back. `settled` once the server answered the detach.
  const detachedMarks = new Map<
    string,
    { discussion: PlacedDiscussion; settled: Promise<void> }
  >();
  const isMounted = (markId: string) =>
    Object.values(mountedMarks[markId] ?? {}).some(Boolean);
  // Blocks this session removed whose discussions still have to be resolved.
  const removedBlocks = new Set<string>();
  // Discussions deleted or moved away, which the query may still hold.
  const goneThreads = new Set<string>();
  // While a block moves to another document its removal waits for the outcome:
  // the block comes back when the move fails, and its discussions follow it
  // when it succeeds.
  let blocksMoving = 0;

  // Elements of the blocks that whole-block discussions point at, by durable
  // block id; undefined while the block is not in the document.
  const [blockElements, setBlockElements] = createStore<
    Record<string, HTMLElement | undefined>
  >({});
  const anchoredBlocks = createMemo(
    () => anchoredBlockIds(commentThreadsData()),
    undefined,
    {
      equals: (a, b) =>
        a.length === b.length && a.every((id, i) => id === b[i]),
    }
  );

  const blockElement = (blockId: string) => {
    const key = wrapper.mapping.idToNodeKeyMap.get(blockId);
    return (key && editor.getElementByKey(key)) || undefined;
  };

  const refreshBlockElements = (fromThisSession: boolean) => {
    // A draft follows its block when the block is turned into another type,
    // and goes with it when anyone deletes the block: there is nothing left
    // to post it to.
    for (const mark of untrack(() => Object.values(marks))) {
      if (!isBlockMark(mark) || mark.existsOnServer) continue;
      const element = blockElement(mark.block.blockId);
      if (element === mark.markNodes.block) continue;
      if (element) setMarks(mark.id, 'markNodes', 'block', element);
      else if (!blocksMoving) setMarks(mark.id, undefined);
    }
    const tracked = untrack(anchoredBlocks);
    // Let go of blocks nothing points at any more.
    for (const blockId of Object.keys(blockElements)) {
      if (!tracked.includes(blockId)) setBlockElements(blockId, undefined);
    }
    for (const blockId of tracked) {
      const element = blockElement(blockId);
      const previous = blockElements[blockId];
      if (previous === element) continue;
      // Only the session that removed a block resolves its discussions; every
      // other session sees the removal arrive from collaboration.
      if (element) removedBlocks.delete(blockId);
      else if (previous && fromThisSession) removedBlocks.add(blockId);
      setBlockElements(blockId, element);
    }
    if (blocksMoving) return;
    const removed = [...removedBlocks];
    removedBlocks.clear();
    if (!canEdit()) return;
    for (const thread of threadsOnRemovedBlocks(
      untrack(commentThreadsData),
      removed
    )) {
      if (goneThreads.has(thread.id)) continue;
      patchThread.mutate({
        parent: parent(),
        rootId: thread.id,
        patch: { resolved: true },
      });
    }
  };
  createEffect(on(anchoredBlocks, () => refreshBlockElements(false)));
  autoRegister(
    editor.registerUpdateListener(({ tags }) =>
      refreshBlockElements(!tags.has(COLLABORATION_TAG))
    )
  );

  const updateMarkPresentation = (
    node: CommentNode,
    element: HTMLElement,
    removedMarkId?: string
  ) => {
    const threads = commentThreadsData();
    const inactive = node.getIDs().every((id) => {
      const owners = threads.filter(
        (thread) =>
          thread.state.anchor?.type === 'markdown' &&
          thread.state.anchor.mark_id === id
      );
      // An overlapping live or unloaded comment keeps its highlight.
      if (owners.some((thread) => !thread.state.deleted_at)) return false;
      return (
        id === removedMarkId || owners.some((thread) => thread.state.deleted_at)
      );
    });
    element.toggleAttribute('data-comment-inactive', inactive);
    // Resolved discussions keep their range but drop the highlight; an
    // overlapping open or unloaded discussion keeps it.
    const resolved = node.getIDs().every((id) => {
      const live = threads.filter(
        (thread) =>
          thread.state.anchor?.type === 'markdown' &&
          thread.state.anchor.mark_id === id &&
          !thread.state.deleted_at
      );
      return live.length > 0 && live.every((thread) => thread.state.resolved);
    });
    element.toggleAttribute('data-comment-resolved', resolved);
  };

  const refreshMarkPresentation = (markId: string) =>
    editor.getEditorState().read(() => {
      for (const [key, element] of Object.entries(mountedMarks[markId] ?? {})) {
        const node = $getNodeByKey<CommentNode>(key);
        if (node && element) updateMarkPresentation(node, element);
      }
    });

  const removeThreadPlacement = (state: MessageThread['state']) => {
    if (state.deleted_at) goneThreads.add(state.root_id);
    else goneThreads.delete(state.root_id);
    if (!state.deleted_at && state.anchor !== null) return;
    const markIds =
      state.deleted_at && state.anchor?.type === 'markdown'
        ? [state.anchor.mark_id]
        : Object.values(marks)
            .filter((mark) => mark?.thread?.threadId === state.root_id)
            .map((mark) => mark!.id);
    for (const markId of markIds) {
      const mark = marks[markId];
      if (mark?.thread && mark.thread.threadId !== state.root_id) continue;
      removedMarks.delete(markId);
      setMarks(markId, undefined);
      if (isBlockMark(mark)) continue;
      // Viewers can hide a deleted highlight without writing the document.
      editor.getEditorState().read(() => {
        for (const [key, element] of Object.entries(
          mountedMarks[markId] ?? {}
        )) {
          const node = $getNodeByKey<CommentNode>(key);
          if (node && element) updateMarkPresentation(node, element, markId);
        }
      });
      // Only an editor's session writes the document, so it removes the
      // persisted mark, including for comments deleted while it was closed.
      if (state.deleted_at && canEdit())
        editor.dispatchCommand(DELETE_COMMENT_COMMAND, [markId, true]);
    }
  };
  onCleanup(
    onThreadStateUpdated((parent, state) => {
      if (parent.type === 'document' && parent.id === documentId)
        removeThreadPlacement(state);
    })
  );

  /** Communicates comment ready to block. */
  const initComments = () => setCommentsInitialized(true);

  const addCommentMark = (
    markId: string,
    markNode: CommentNode,
    markElement: HTMLElement,
    hasServerThread: boolean,
    isDraft: boolean,
    isLocal: boolean
  ) => {
    const markNodeKey = markNode.getKey();
    updateMarkPresentation(markNode, markElement);
    // Every edit inside a mark reports it again; only its return counts.
    const returned = !isMounted(markId);
    if (!mountedMarks[markId]) setMountedMarks(markId, {});
    setMountedMarks(markId, markNodeKey, markElement);
    if (returned && detachedMarks.has(markId))
      fireAndForget(reattachThread(markId), 'comment-reattach');
    const existing = marks[markId];

    if (existing) {
      if (existing.existsOnServer) markElement.classList.remove('draft');
      setMarks(markId, 'markNodes', markNodeKey, markElement);
      return;
    }

    if (isDraft && !isLocal) {
      return;
    }

    if (isDraft) {
      Telemetry.info('comment.draft.mounted', {
        'document.id': documentId,
        'comment.mark_id': markId,
      });
    }

    setMarks(markId, {
      id: markId,
      existsOnServer: hasServerThread,
      isDraft,
      markNodes: {
        [markNodeKey]: markElement,
      },
    });
  };

  const deleteNewComments = useDeleteNewComments();

  const detachThread = (markId: string, discussion: PlacedDiscussion) => {
    const detach = async () => {
      try {
        await patchThread.mutateAsync({
          parent: parent(),
          rootId: discussion.rootId,
          patch: { detach_anchor: true },
        });
      } catch {
        // The mutation reports its own failure. The server may still have
        // applied it, so text that returns places the discussion regardless.
      }
    };
    detachedMarks.set(markId, { discussion, settled: detach() });
  };

  const detachRemovedThreads = () => {
    if (blocksMoving || !canEdit()) return;
    for (const thread of commentThreadsData()) {
      if (goneThreads.has(thread.id)) continue;
      const anchor = thread.state.anchor;
      if (anchor?.type !== 'markdown' || !removedMarks.has(anchor.mark_id))
        continue;
      removedMarks.delete(anchor.mark_id);
      // Undo can restore the range before a paged thread has loaded.
      if (isMounted(anchor.mark_id)) continue;
      detachThread(anchor.mark_id, {
        rootId: thread.id,
        place: { markId: anchor.mark_id, markedText: anchor.marked_text },
      });
    }
  };

  /** Put a discussion back on its text once that text is in the document again. */
  const reattachThread = async (markId: string) => {
    const entry = detachedMarks.get(markId);
    if (!entry) return;
    await entry.settled;
    // Deleted again, or already handled for another range of the same mark.
    if (detachedMarks.get(markId) !== entry || !isMounted(markId)) return;
    detachedMarks.delete(markId);
    const { discussion } = entry;
    if (goneThreads.has(discussion.rootId)) return;
    const outcome = await Telemetry.span(
      'document.comment.reattach',
      async (span) => {
        span.setAttr('document.id', documentId);
        span.setAttr('comment.mark_id', markId);
        span.setAttr('comment.root_id', discussion.rootId);
        const outcome = await returnDiscussionToMark(
          discussion,
          documentId,
          span
        );
        span.setAttr('comment.reattach_outcome', outcome);
        return outcome;
      }
    );
    if (outcome === 'gone' || detachedMarks.has(markId)) return;
    if (outcome === 'failed') {
      // The next time the text comes back is another chance.
      detachedMarks.set(markId, entry);
      if (isMounted(markId)) toast.failure(t('common.discussionReattachError'));
      return;
    }
    // Deleted again while the request ran: its mark had no thread bound yet,
    // so nothing else would take the discussion off the missing text.
    if (isMounted(markId)) return;
    // A moving block takes its discussions along, or comes back with them.
    if (blocksMoving) {
      removedMarks.add(markId);
      return;
    }
    removedMarks.delete(markId);
    detachThread(markId, discussion);
  };

  autoRegister(
    editor.registerCommand(
      BLOCK_MOVE_COMMAND,
      (phase) => {
        // This view may have opened after the move started.
        blocksMoving = Math.max(
          0,
          blocksMoving + (phase === 'started' ? 1 : -1)
        );
        if (!blocksMoving) {
          refreshBlockElements(false);
          detachRemovedThreads();
        }
        return false;
      },
      COMMAND_PRIORITY_EDITOR
    )
  );

  const removeCommentMark = (
    markId: string,
    markNodeKey: string,
    lastRangeRemoved: boolean
  ) => {
    if (mountedMarks[markId]) {
      setMountedMarks(markId, markNodeKey, undefined);
      if (!Object.values(mountedMarks[markId] ?? {}).some(Boolean)) {
        setMountedMarks(markId, undefined);
      }
    }
    const existing = marks[markId];
    if (lastRangeRemoved && existing?.existsOnServer && canEdit()) {
      removedMarks.add(markId);
      detachRemovedThreads();
    }

    if (!existing) return;
    setMarks(markId, 'markNodes', markNodeKey, undefined);
    if (!Object.values(marks[markId]?.markNodes ?? {}).some(Boolean)) {
      setMarks(markId, undefined);
    }
  };

  // Others see this user as commenting while a thread or a new comment is open.
  createEffect(() =>
    setDocumentCommenting(editor, activeCommentThreadSignal() != null)
  );
  onCleanup(() => setDocumentCommenting(editor, false));

  // Remove the temporary draft comment when the active thread is cleared
  createEffect(() => {
    const activeThreadId = activeCommentThreadSignal();
    if (!activeThreadId) {
      deleteNewComments(false);
      editor.dispatchCommand(SELECT_BLOCK_COMMENT_COMMAND, null);
      return;
    }

    const thread = threadStore.get[activeThreadId];
    if (!thread) return;

    const markId = thread.anchorId;
    const existingMarkIds = untrack(activeMarkIdsSignal);
    if (
      existingMarkIds.length > 0 &&
      existingMarkIds.every((id) => id === markId)
    ) {
      return;
    }

    if (isBlockMark(untrack(() => marks[markId]))) {
      editor.dispatchCommand(SELECT_BLOCK_COMMENT_COMMAND, markId);
      return;
    }
    editor.dispatchCommand(MARK_SELECTED_COMMENT_COMMAND, [markId]);
  });

  // Sync active mark selections to thread signals
  createEffect(() => {
    const activeMarkIds = activeMarkIdsSignal();
    if (activeMarkIds.length === 0) {
      activeCommentThreadSignal.set(null);
      highlightedCommentThreadsSignal.set([]);
      return;
    }

    const threadIds: ThreadId[] = [];
    for (const id of activeMarkIds) {
      const mark = marks[id];
      if (!mark) continue;
      if (mark.thread == null) {
        activeCommentThreadSignal.set(DRAFT_THREAD_ID);
        return;
      } else {
        threadIds.push(mark.thread.threadId);
      }
    }

    // Keep an explicitly activated thread (e.g. the touch toolbar's
    // "Show comment") active while the caret still sits in its mark — this
    // effect re-runs on every editor update, and clobbering it would snap
    // the comment drawer shut right after it opens.
    activeCommentThreadSignal.set((current) =>
      current != null && threadIds.includes(current) ? current : null
    );
    highlightedCommentThreadsSignal.set(threadIds);
  });

  // A selected block discussion outlines its block, as a selected mark
  // highlights its text.
  createEffect(() => {
    const elements = commentState.activeMarkIds
      .map((id) => marks[id])
      .filter(isBlockMark)
      .map((mark) => mark.markNodes.block);
    for (const element of elements)
      element?.classList.add(COMMENT_BLOCK_SELECTED_CLASS);
    onCleanup(() => {
      for (const element of elements)
        element?.classList.remove(COMMENT_BLOCK_SELECTED_CLASS);
    });
  });

  // Compute visible comment threads from marks
  const highlightComments = createMemo(() => {
    const currentUserId = userId();
    const out: (Root | Reply)[] = [];
    for (const mark of Object.values(marks ?? {})) {
      if (!mark) continue;

      if (!mark.existsOnServer) {
        if (!currentUserId) {
          console.error('User ID not found');
          continue;
        }
        const rootComment: Root = {
          id: DRAFT_THREAD_ID,
          rootId: DRAFT_THREAD_ID,
          text: '',
          owner: currentUserId,
          author: currentUserId,
          createdAt: new Date(),
          isNew: true,
          children: [],
          replyCount: 0,
          threadId: DRAFT_THREAD_ID,
          anchorId: mark.id,
        };
        out.push(rootComment);
        continue;
      }

      const result = getHighlightThread(mark);
      if (!result) continue;
      out.push(result.root);
      result.replies.forEach((reply) => out.push(reply));
    }
    return out;
  });

  // Sync highlight comments to commentsStore and threadStore
  createEffect(() => {
    const setComments = commentsStore.set;
    const setThreads = threadStore.set;

    setComments(reconcile({}));

    const combinedComments = highlightComments() ?? [];
    const serverThreads: ThreadStore = {};

    for (const comment of combinedComments) {
      if (isRoot(comment)) {
        serverThreads[comment.threadId] = comment;
      }
      setComments(comment.id, comment);
    }

    setThreads(reconcile(serverThreads, { merge: true, key: 'id' }));
  });

  // Map server comment threads to mark metadata once marks are initialized
  createEffect(() => {
    if (!commentState.commentMarksInitialized) return;
    if (!messageQuery.isSuccess) return;

    detachRemovedThreads();

    const commentThreads = commentThreadsData() ?? [];
    const blockMarkIds = new Set<string>();
    const mappedAnchors = commentThreads.map((commentThread) => {
      const anchor = commentThread.state.anchor;
      if (commentThread.state.deleted_at) return undefined;
      const block = blockAnchorOf(commentThread);
      if (block) {
        const element = blockElements[block.blockId];
        if (!element) return undefined;
        const rootId = commentThread.state.root_id;
        const id = blockMarkId(block.blockId, rootId);
        blockMarkIds.add(id);
        const comments = [commentThread, ...commentThread.thread.preview];
        return {
          id,
          markNodes: { block: element },
          owner: commentThread.state.user_id,
          existsOnServer: true,
          isDraft: false,
          block: { ...block, rootId },
          thread: {
            threadId: rootId,
            rootId: comments[0].id,
            anchorId: id,
            comments,
            replyCount: commentThread.thread.reply_count,
            isResolved: commentThread.state.resolved,
          },
        } satisfies Mark;
      }
      if (anchor?.type !== 'markdown') {
        untrack(() => removeThreadPlacement(commentThread.state));
        return undefined;
      }
      const anchorId = anchor.mark_id;
      const sortedComments = [commentThread, ...commentThread.thread.preview];
      const rootComment = sortedComments[0];
      const markNodes = mountedMarks[anchorId];
      if (!markNodes) return undefined;

      const highlight: Mark = {
        id: anchorId,
        markNodes: markNodes ?? {},
        owner: commentThread.state.user_id,
        existsOnServer: true,
        isDraft: false,
        thread: {
          threadId: commentThread.state.root_id,
          rootId: rootComment.id,
          anchorId: anchorId,
          comments: sortedComments,
          replyCount: commentThread.thread.reply_count,
          isResolved: commentThread.state.resolved,
        },
      };

      return highlight;
    });

    // A block discussion leaves the margin with its block or its thread; a
    // draft stays until it is posted or discarded.
    // Untracked: the marks set below must not re-run this effect.
    untrack(() => {
      for (const mark of Object.values(marks)) {
        if (
          isBlockMark(mark) &&
          mark.existsOnServer &&
          !blockMarkIds.has(mark.id)
        )
          setMarks(mark.id, undefined);
      }
    });

    for (const anchor of mappedAnchors) {
      if (!anchor) continue;
      if (isBlockMark(anchor)) {
        setMarks(anchor.id, anchor);
        continue;
      }
      for (const element of Object.values(anchor.markNodes)) {
        element?.classList.remove('draft');
        element?.removeAttribute('data-comment-inactive');
      }
      untrack(() => refreshMarkPresentation(anchor.id));
      setMarks(anchor.id, anchor);
    }

    // Bind live owners first: a newer discussion may reuse a deleted mark ID.
    for (const thread of commentThreads) {
      const anchor = thread.state.anchor;
      // Retained identities recover deletes missed while the document was
      // closed, regardless of whether metadata or Loro marks arrive first.
      if (
        thread.state.deleted_at &&
        anchor?.type === 'markdown' &&
        mountedMarks[anchor.mark_id]
      )
        untrack(() => removeThreadPlacement(thread.state));
    }
  });

  // Navigate to the comment named by the URL `comment_id`, once per
  // navigation, after comments load. Latched on navigations of `comment_id`
  // (not `target.messageId()`, which also tracks the resolve query) so a
  // settling GET cannot re-arm and steal focus from a later user action such as
  // opening a thread or starting a draft, while a repeat click on a link to the
  // same comment still navigates. Once a link has navigated the block, a value
  // change without a navigation is the URL `comment_id` showing through after a
  // navigation that cleared it, and is not a request to go there.
  const commentNavigationCount = useParamNavigationCount(URL_PARAMS.commentId);
  const navigation = createMemo(
    on(
      [() => props.activeComment?.(), commentNavigationCount],
      ([comment, count], previous, current: number = 0) => {
        const [previousComment, previousCount] = previous ?? [];
        return count !== previousCount ||
          (count === 0 && comment !== previousComment)
          ? current + 1
          : current;
      }
    )
  );
  let handledNavigation: number | undefined;
  const takenOver = createLinkTakeover(() => String(navigation()));
  createEffect(() => {
    const rawComment = props.activeComment?.() ?? undefined;
    if (!rawComment || untrack(navigation) === handledNavigation) return;

    // The following reads resolve asynchronously; the effect re-runs and
    // completes the navigation once they are ready, then latches.
    const commentId = target.messageId() ?? undefined;
    if (!commentId) return;
    if (!commentState.commentMarksInitialized) return;
    // Marks are published during Lexical initialization, before its initial
    // selection and layout have settled. Keep the navigation pending until
    // the editor is ready to honor it.
    if (!state.editor.md.locationReady) return;

    const commentThreads = commentThreadsData() ?? [];
    const targetThread = commentThreads.find(
      (thread) => thread.id === target.rootId()
    );
    // Anchor metadata not loaded yet (e.g. a freshly posted root): wait for it
    // rather than dropping the link.
    if (targetThread && targetThread.state.anchor === undefined) return;
    if (targetThread && targetThread.state.anchor === null) {
      // Resolved as unanchored (a Discussion root): nothing to open in the margin.
      activeCommentThreadSignal.set(null);
      setHighlightedId(null);
      handledNavigation = untrack(navigation);
      return;
    }

    const comment =
      commentsStore.get[commentId] ?? commentsStore.get[target.rootId() ?? ''];
    if (!comment) return;
    const mark = marks[comment.anchorId];
    const firstEl = Object.values(mark?.markNodes ?? {}).find(
      (element) => element !== undefined
    );
    if (!firstEl) return;
    onElementConnect(firstEl, () => {
      handledNavigation = untrack(navigation);
      setHighlightedId(commentId);
      // A reader who scrolled, typed or pressed since the link opened keeps
      // their place; the comment is still highlighted and its thread opens.
      if (!takenOver(String(handledNavigation))) {
        // On touch the thread opens in a drawer over the window's bottom.
        jumpToLinkedElement(
          firstEl,
          isTouchDevice() ? THREAD_DRAWER_HEIGHT / 100 : 0
        );
        holdLinkedElement(firstEl);
      }
      activeCommentThreadSignal.set(comment.threadId);
    });
  });

  autoRegister(
    editor.registerCommand(
      SELECTION_CHANGE_COMMAND,
      () => {
        if (highlightedId() === null) return false;
        setHighlightedId(null);
        return false;
      },
      COMMAND_PRIORITY_LOW
    )
  );

  const localDraft = createLocalCommentDraft({
    userId,
    hasPostedComment: (markId) => hasPostedComment(documentId, markId),
    editor,
    manager: props.loroManager,
    mapping: wrapper.mapping,
    interactable: wrapper.isInteractable,
    source: () => {
      const source = documentSource();
      return source.type === 'sync' ? source.source : undefined;
    },
    add: (id, element, publication) => {
      setMarks(id, {
        id,
        existsOnServer: false,
        isDraft: true,
        owner: userId(),
        markNodes: { draft: element },
        publication,
      });
    },
    remove: (id) => {
      // A posted mark has its own mounted ranges by now.
      if (marks[id]?.existsOnServer)
        setMarks(id, 'markNodes', 'draft', undefined);
      else setMarks(id, undefined);
    },
  });

  autoRegister(
    editor.registerCommand(
      COMMENT_ON_BLOCK_COMMAND,
      (nodeKey) => {
        const owner = userId();
        if (!permissions.canComment() || !owner) return false;
        const node = $getNodeByKey(nodeKey);
        const blockId = node ? $getId(node) : null;
        const element = editor.getElementByKey(nodeKey);
        if (!node || !blockId || !element) return false;
        // Choosing Comment again on a block keeps the draft already open on
        // it. A draft being posted is no longer a draft.
        const open = Object.values(marks).find(
          (mark) =>
            isBlockMark(mark) &&
            mark.block.blockId === blockId &&
            !mark.existsOnServer &&
            mark.isDraft
        );
        if (open) {
          editor.dispatchCommand(SELECT_BLOCK_COMMENT_COMMAND, open.id);
          return true;
        }
        deleteNewComments();
        const rootId = newMessageId();
        const id = blockMarkId(blockId, rootId);
        setMarks(id, {
          id,
          existsOnServer: false,
          isDraft: true,
          owner,
          markNodes: { block: element },
          block: { blockId, blockType: node.getType(), rootId },
        });
        Telemetry.info('comment.block_draft.created', {
          'document.id': documentId,
          'comment.block_type': node.getType(),
        });
        editor.dispatchCommand(SELECT_BLOCK_COMMENT_COMMAND, id);
        return true;
      },
      COMMAND_PRIORITY_EDITOR
    )
  );

  plugins.use(
    commentPlugin({
      ops: {
        add: addCommentMark,
        remove: removeCommentMark,
        setActiveIds: setActiveMarkIds,
        init: initComments,
      },
      peerId: currentPeerId,
      documentId,
      draft: localDraft,
    })
  );

  return <localDraft.Highlight />;
};
