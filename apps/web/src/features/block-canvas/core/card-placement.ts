import type { GraphicsDocument, Point } from '@rox-one/graphics';

/** How far a card moves aside from one already there. */
const STEP = 24;
/** Closer than this, one card hides the other. */
const HIDES = STEP / 2;

/**
 * Where a document card can go so that it does not cover another one: `point`
 * is its middle, moved down and right past the cards already sitting there.
 */
export function freeCardPoint(
  document: Pick<GraphicsDocument, 'items'>,
  point: Point,
  size: { width: number; height: number }
): Point {
  const taken = Object.values(document.items).flatMap((item) =>
    item.type === 'document'
      ? [{ x: item.transform[4], y: item.transform[5] }]
      : []
  );
  const free = { ...point };
  const covered = () =>
    taken.some(
      (card) =>
        Math.abs(card.x - (free.x - size.width / 2)) < HIDES &&
        Math.abs(card.y - (free.y - size.height / 2)) < HIDES
    );
  while (covered()) {
    free.x += STEP;
    free.y += STEP;
  }
  return free;
}
