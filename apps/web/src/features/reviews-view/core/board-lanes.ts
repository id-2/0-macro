/** Space around and between the board's lanes, in pixels. */
const LANE_GAP = 16;

const laneStart = (index: number, laneWidth: number) =>
  LANE_GAP + index * (laneWidth + LANE_GAP);

export type BoardViewport = {
  scrollLeft: number;
  width: number;
  laneWidth: number;
};

/** Whether a lane shows whole; before the board is measured, all count. */
export function laneInView(index: number, viewport: BoardViewport): boolean {
  if (viewport.laneWidth <= 0 || viewport.width <= 0) return true;
  const start = laneStart(index, viewport.laneWidth);
  // A lane wider than the viewport shows when its start does.
  const end = start + Math.min(viewport.laneWidth, viewport.width - LANE_GAP);
  return (
    start >= viewport.scrollLeft - 1 &&
    end <= viewport.scrollLeft + viewport.width + 1
  );
}

/** Where to scroll so a lane is the first one shown. */
export const laneScrollLeft = (index: number, laneWidth: number) =>
  laneStart(index, laneWidth) - LANE_GAP;
