import { describe, expect, it } from 'vitest';
import { kanbanBoardPosition } from './kanban-board-position';

const lanes = (...cards: number[]) =>
  cards.map((count, index) => ({
    id: String(index),
    label: `Lane ${index}`,
    itemIds: Array.from({ length: count }, (_, card) => `${index}-${card}`),
  }));

describe('kanbanBoardPosition', () => {
  it('says nothing when every lane fits', () => {
    expect(
      kanbanBoardPosition(lanes(1, 1), {
        offset: 0,
        width: 800,
        laneWidth: 300,
      })
    ).toBeUndefined();
  });

  it('points to cards past the edge of empty lanes', () => {
    expect(
      kanbanBoardPosition(lanes(0, 0, 0, 1), {
        offset: 0,
        width: 700,
        laneWidth: 300,
      })
    ).toEqual({
      first: 1,
      last: 2,
      total: 4,
      cardsBefore: false,
      cardsAfter: true,
    });
  });

  it('follows the scroll to the last lane', () => {
    expect(
      kanbanBoardPosition(lanes(2, 0, 0, 1), {
        offset: 580,
        width: 700,
        laneWidth: 300,
      })
    ).toMatchObject({
      first: 3,
      last: 4,
      cardsBefore: true,
      cardsAfter: false,
    });
  });

  it('names the nearest lane when none is half in view', () => {
    expect(
      kanbanBoardPosition(lanes(1, 1, 1), {
        offset: 332,
        width: 100,
        laneWidth: 300,
      })
    ).toMatchObject({ first: 2, last: 2 });
  });
});
