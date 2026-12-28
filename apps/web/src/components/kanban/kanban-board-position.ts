import type { KanbanBoardColumn } from './kanban-board-types';

/** The space between lanes, and before the first and after the last. */
export const KANBAN_LANE_GAP = 16;

export type KanbanBoardPosition = {
  /** Lanes shown at least by half, counted from 1. */
  first: number;
  last: number;
  total: number;
  /** Whether lanes out of view hold cards. */
  cardsBefore: boolean;
  cardsAfter: boolean;
};

/**
 * Which lanes a board scrolled to `offset` shows, or nothing when all fit.
 * A board can open on empty lanes while its cards sit past the edge.
 */
export function kanbanBoardPosition(
  columns: readonly KanbanBoardColumn[],
  view: { offset: number; width: number; laneWidth: number }
): KanbanBoardPosition | undefined {
  const step = view.laneWidth + KANBAN_LANE_GAP;
  const needed = KANBAN_LANE_GAP + columns.length * step;
  if (columns.length === 0 || view.width <= 0 || needed <= view.width + 1)
    return undefined;
  const middle = (index: number) =>
    KANBAN_LANE_GAP + index * step + view.laneWidth / 2;
  const shown = columns.flatMap((_, index) =>
    middle(index) >= view.offset && middle(index) <= view.offset + view.width
      ? [index]
      : []
  );
  // A pane narrower than half a lane, or one past the last lane, has no lane
  // half in view: take the nearest.
  const nearest = Math.min(
    columns.length - 1,
    Math.max(0, Math.round((view.offset - KANBAN_LANE_GAP) / step))
  );
  const first = shown[0] ?? nearest;
  const last = shown.at(-1) ?? nearest;
  const hasCards = (part: readonly KanbanBoardColumn[]) =>
    part.some((column) => column.itemIds.length > 0);
  return {
    first: first + 1,
    last: last + 1,
    total: columns.length,
    cardsBefore: hasCards(columns.slice(0, first)),
    cardsAfter: hasCards(columns.slice(last + 1)),
  };
}
