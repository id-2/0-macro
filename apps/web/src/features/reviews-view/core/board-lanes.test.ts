import { describe, expect, it } from 'vitest';
import { laneInView, laneScrollLeft } from './board-lanes';

describe('laneInView', () => {
  const viewport = { scrollLeft: 0, width: 900, laneWidth: 272 };

  it('counts only lanes that show whole', () => {
    expect([0, 1, 2, 3].map((index) => laneInView(index, viewport))).toEqual([
      true,
      true,
      true,
      false,
    ]);
  });

  it('shows a lane first after scrolling to it', () => {
    const scrollLeft = laneScrollLeft(3, viewport.laneWidth);
    expect(laneInView(3, { ...viewport, scrollLeft })).toBe(true);
    expect(laneInView(2, { ...viewport, scrollLeft })).toBe(false);
  });

  it('counts a lane wider than the viewport once its start shows', () => {
    expect(laneInView(0, { scrollLeft: 0, width: 200, laneWidth: 272 })).toBe(
      true
    );
  });

  it('hides no lane before the board is measured', () => {
    expect(laneInView(5, { scrollLeft: 0, width: 0, laneWidth: 0 })).toBe(true);
  });
});
