import {
  type GraphicsDocument,
  type Point,
  worldMatrix,
} from '@rox-one/graphics';

/** How far a card moves aside from one already there. */
const STEP = 24;
/** Closer than this, one card hides the other. */
const HIDES = STEP / 2;

/**
 * Where a document card can go so that it does not cover another one: `point`
 * is its middle, moved down and right past the cards already sitting there.
 */
export function freeCardPoint(
  document: GraphicsDocument,
  point: Point,
  size: { width: number; height: number }
): Point {
  const taken = Object.values(document.items).flatMap((item) => {
    if (item.type !== 'document') return [];
    // A card in a group or frame is placed relative to it.
    const matrix = worldMatrix(document, item.id);
    return [{ x: matrix[4], y: matrix[5] }];
  });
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
