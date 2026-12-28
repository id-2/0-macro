import { thrownResultErrorHasCode } from '@core/util/result';
import type { TraceContext } from '@rox-one/observability';
import type { ThreadState } from '@service-storage/generated/schemas/threadState';
import {
  entityMessagesClient,
  type MessageCursor,
  type MessageParent,
} from '@service-storage/messages';
import { applyThreadState } from './sync';
import { invalidateMessageTimeline } from './timeline';

/** A discussion on marked text, as the server knows it. */
export type MarkedDiscussion = {
  rootId: string;
  markId: string;
  markedText?: string | null;
};

const documentParent = (id: string): MessageParent => ({
  type: 'document',
  id,
});

/**
 * The live discussions on these marks. Read from the server: the open
 * document may still be loading its comments.
 */
export async function fetchDiscussionsOnMarks(
  documentId: string,
  markIds: ReadonlySet<string>,
  span: TraceContext
): Promise<MarkedDiscussion[]> {
  const found: MarkedDiscussion[] = [];
  if (markIds.size === 0) return found;
  let cursor: MessageCursor | null | undefined;
  do {
    const selection = {
      anchored: true,
      limit: 100,
      cursor: cursor ?? undefined,
    };
    const page = await span.run(() =>
      entityMessagesClient.list(documentParent(documentId), selection)
    );
    for (const { state } of page.items) {
      if (state.anchor?.type !== 'markdown' || state.deleted_at) continue;
      if (!markIds.has(state.anchor.mark_id)) continue;
      found.push({
        rootId: state.root_id,
        markId: state.anchor.mark_id,
        markedText: state.anchor.marked_text,
      });
    }
    cursor = page.next_cursor;
  } while (cursor);
  return found;
}

async function placeDiscussion(
  { rootId, markId, markedText }: MarkedDiscussion,
  documentId: string,
  toDocumentId: string,
  span: TraceContext
): Promise<void> {
  const from = documentParent(documentId);
  const place = () =>
    span.run(() =>
      entityMessagesClient.moveThread(from, rootId, {
        document_id: toDocumentId,
        mark_id: markId,
        marked_text: markedText,
      })
    );
  // Repeating a move is safe, and its answer may have been lost.
  let state: ThreadState;
  try {
    state = await place();
  } catch {
    state = await place();
  }
  applyThreadState(
    from,
    documentId === toDocumentId
      ? state
      : { ...state, deleted_at: state.updated_at }
  );
}

/**
 * Put a discussion back on its mark in the document it is in. `gone` when that
 * document no longer has it: it was deleted, or moved away with its text.
 */
export async function returnDiscussionToMark(
  discussion: MarkedDiscussion,
  documentId: string,
  span: TraceContext
): Promise<'placed' | 'gone' | 'failed'> {
  try {
    await placeDiscussion(discussion, documentId, documentId, span);
    return 'placed';
  } catch (error) {
    return thrownResultErrorHasCode(error, 'NOT_FOUND') ? 'gone' : 'failed';
  }
}

/**
 * Put discussions on their marks in another document, or back on them in the
 * same one: taking marked text out of a document detaches its discussion.
 * False when any of them could not be placed; those stay where they were.
 */
export async function placeDiscussions(
  discussions: MarkedDiscussion[],
  documentId: string,
  toDocumentId: string,
  span: TraceContext
): Promise<boolean> {
  const results = await Promise.allSettled(
    discussions.map((discussion) =>
      placeDiscussion(discussion, documentId, toDocumentId, span)
    )
  );
  if (documentId !== toDocumentId && discussions.length > 0)
    await invalidateMessageTimeline(documentParent(toDocumentId));
  return results.every((result) => result.status === 'fulfilled');
}
