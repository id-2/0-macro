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

/** What a discussion is on: marked text, or a whole block. */
export type DiscussionPlace =
  | { markId: string; markedText?: string | null }
  | { blockId: string };

/** A discussion on a document's text or block, as the server knows it. */
export type PlacedDiscussion = { rootId: string; place: DiscussionPlace };

const documentParent = (id: string): MessageParent => ({
  type: 'document',
  id,
});

/**
 * The live discussions on these marks and blocks. Read from the server: the
 * open document may still be loading its comments.
 */
export async function fetchDiscussionsOn(
  documentId: string,
  on: { markIds: ReadonlySet<string>; blockIds: ReadonlySet<string> },
  span: TraceContext
): Promise<PlacedDiscussion[]> {
  const found: PlacedDiscussion[] = [];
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
      const { anchor, root_id: rootId } = state;
      if (!anchor || state.deleted_at) continue;
      if (anchor.type === 'markdown' && on.markIds.has(anchor.mark_id)) {
        const { mark_id: markId, marked_text: markedText } = anchor;
        found.push({ rootId, place: { markId, markedText } });
      }
      if (anchor.type === 'markdown_block' && on.blockIds.has(anchor.block_id))
        found.push({ rootId, place: { blockId: anchor.block_id } });
    }
    cursor = page.next_cursor;
  } while (cursor);
  return found;
}

async function placeDiscussion(
  { rootId, place }: PlacedDiscussion,
  documentId: string,
  toDocumentId: string,
  span: TraceContext
): Promise<void> {
  const from = documentParent(documentId);
  const move = () =>
    span.run(() =>
      entityMessagesClient.moveThread(from, rootId, {
        document_id: toDocumentId,
        ...('blockId' in place
          ? { block_id: place.blockId }
          : { mark_id: place.markId, marked_text: place.markedText }),
      })
    );
  // Repeating a move is safe, and its answer may have been lost.
  let state: ThreadState;
  try {
    state = await move();
  } catch {
    state = await move();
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
  discussion: PlacedDiscussion,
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
 * Put discussions on their place in another document, or back on it in the
 * same one: taking marked text out of a document detaches its discussion.
 * False when any of them could not be placed; those stay where they were.
 */
export async function placeDiscussions(
  discussions: PlacedDiscussion[],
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
