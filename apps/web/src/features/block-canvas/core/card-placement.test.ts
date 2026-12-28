import { createScene, translation } from '@rox-one/graphics';
import { describe, expect, it } from 'vitest';
import { freeCardPoint } from './card-placement';

const SIZE = { width: 340, height: 136 };

/** A board with document cards whose middles are at `points`. */
const boardWith = (...points: { x: number; y: number }[]) =>
  createScene(
    points.map(({ x, y }, index) => ({
      id: `card-${index}`,
      type: 'document' as const,
      placement: { parentId: 'scene-root', sortKey: `a${index}` },
      transform: translation(x - SIZE.width / 2, y - SIZE.height / 2),
      appearance: { fill: 'transparent', stroke: 'transparent' },
      geometry: { ...SIZE, documentId: 'doc', fileType: 'md', name: 'Doc' },
    }))
  );

describe('freeCardPoint', () => {
  it('keeps the point when no card is there', () => {
    const point = { x: 100, y: 50 };
    expect(freeCardPoint(boardWith(), point, SIZE)).toEqual(point);
    expect(freeCardPoint(boardWith({ x: 400, y: 50 }), point, SIZE)).toEqual(
      point
    );
  });

  it('steps past every card in the way', () => {
    const point = { x: 100, y: 50 };
    const board = boardWith(point, { x: 124, y: 74 });
    expect(freeCardPoint(board, point, SIZE)).toEqual({ x: 148, y: 98 });
  });
});
