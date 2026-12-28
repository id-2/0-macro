import { createSignal } from 'solid-js';
import type { CanvasAsset } from '../core/assets';

/**
 * Cards sent to a board from elsewhere in the app, waiting for that board to
 * open. The open editor puts them on, so a card arrives like any other insert:
 * with undo, saving and reference tracking. Kept in memory only.
 */
interface PendingCard {
  boardId: string;
  asset: CanvasAsset;
  sentAt: number;
}

/** A board that did not open in this time does not surprise anyone later. */
const EXPIRES_MS = 60_000;

const [pending, setPending] = createSignal<readonly PendingCard[]>([]);

const waitingFor = (boardId: string) => {
  const oldest = Date.now() - EXPIRES_MS;
  return pending().filter(
    (card) => card.boardId === boardId && card.sentAt >= oldest
  );
};

/** Leave a card for a board; it goes on once the board is open. */
export function sendCardToBoard(boardId: string, asset: CanvasAsset) {
  setPending((cards) => [...cards, { boardId, asset, sentAt: Date.now() }]);
}

export const hasPendingCards = (boardId: string) =>
  waitingFor(boardId).length > 0;

/** Take a board's cards: each is handed out once, however many views it has. */
export function takePendingCards(boardId: string): CanvasAsset[] {
  const cards = waitingFor(boardId);
  if (pending().some((card) => card.boardId === boardId))
    setPending((all) => all.filter((card) => card.boardId !== boardId));
  return cards.map((card) => card.asset);
}
