import { applyThreadState } from '@queries/messages/sync';
import { invalidateMessageTimeline } from '@queries/messages/timeline';
import { $isCommentNode } from '@rox-one/lexical-core';
import {
  entityMessagesClient,
  type MessageCursor,
  type MessageParent,
} from '@service-storage/messages';
import { $isElementNode, type LexicalNode } from 'lexical';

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

/** Ids of the saved comment marks in and under a node. */
export function $commentMarkIds(node: LexicalNode): string[] {
  if (!$isElementNode(node)) return [];
  const own = $isCommentNode(node) && !node.getIsDraft() ? node.getIDs() : [];
  return [...own, ...node.getChildren().flatMap($commentMarkIds)];
}

/**
 * The live discussions on these marks. Read from the server: the open
 * document may still be loading its comments.
 */
export async function fetchDiscussionsOnMarks(
  documentId: string,
  markIds: ReadonlySet<string>
): Promise<MarkedDiscussion[]> {
  const found: MarkedDiscussion[] = [];
  if (markIds.size === 0) return found;
  let cursor: MessageCursor | null | undefined;
  do {
    const page = await entityMessagesClient.list(documentParent(documentId), {
      anchored: true,
      limit: 100,
      cursor: cursor ?? undefined,
    });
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

/**
 * Put discussions on their marks in another document, or back on them in the
 * same one: taking marked text out of a document detaches its discussion.
 * False when any of them could not be placed; those stay where they were.
 */
export async function placeDiscussions(
  discussions: MarkedDiscussion[],
  documentId: string,
  toDocumentId: string
): Promise<boolean> {
  const from = documentParent(documentId);
  const to = documentParent(toDocumentId);
  const place = ({ rootId, markId, markedText }: MarkedDiscussion) =>
    entityMessagesClient.moveThread(from, rootId, {
      document_id: toDocumentId,
      mark_id: markId,
      marked_text: markedText,
    });
  const results = await Promise.allSettled(
    discussions.map(async (discussion) => {
      // Repeating a move is safe, and its answer may have been lost.
      const state = await place(discussion).catch(() => place(discussion));
      applyThreadState(
        from,
        documentId === toDocumentId
          ? state
          : { ...state, deleted_at: state.updated_at }
      );
    })
  );
  if (documentId !== toDocumentId && discussions.length > 0)
    await invalidateMessageTimeline(to);
  return results.every((result) => result.status === 'fulfilled');
}
