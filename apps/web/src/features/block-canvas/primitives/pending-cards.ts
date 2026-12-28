import { type Span, Telemetry } from '@rox-one/observability';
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
  /** From the person's choice until the card is placed, refused or dropped. */
  span: Span;
  expiry: ReturnType<typeof setTimeout>;
}

/** A board that did not open in this time does not surprise anyone later. */
const EXPIRES_MS = 60_000;

const [pending, setPending] = createSignal<readonly PendingCard[]>([]);

function settle(card: PendingCard, outcome: 'placed' | 'refused' | 'expired') {
  clearTimeout(card.expiry);
  card.span.setAttr('canvas.add_card.outcome', outcome);
  card.span.end();
}

/** Leave a card for a board; it goes on once the board is open. */
export function sendCardToBoard(
  boardId: string,
  asset: CanvasAsset,
  onExpired: () => void
) {
  const span = Telemetry.span('canvas.add_card');
  span.setAttr('canvas.id', boardId);
  span.setAttr('document.id', asset.id);
  const card: PendingCard = {
    boardId,
    asset,
    span,
    expiry: setTimeout(() => {
      setPending((cards) => cards.filter((other) => other !== card));
      settle(card, 'expired');
      onExpired();
    }, EXPIRES_MS),
  };
  setPending((cards) => [...cards, card]);
}

export const hasPendingCards = (boardId: string) =>
  pending().some((card) => card.boardId === boardId);

/** Take a board's cards: each is handed out once, however many views it has. */
export function takePendingCards(
  boardId: string,
  outcome: 'placed' | 'refused'
): CanvasAsset[] {
  const cards = pending().filter((card) => card.boardId === boardId);
  if (cards.length === 0) return [];
  setPending((all) => all.filter((card) => card.boardId !== boardId));
  return cards.map((card) => {
    settle(card, outcome);
    return card.asset;
  });
}
