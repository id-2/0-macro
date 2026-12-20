/** Height of a rail nav button (`size-10`). */
const RAIL_ITEM_HEIGHT = 40;
/** Space between rail nav buttons (the list's `gap-1`). */
const RAIL_ITEM_GAP = 4;
/** Space above the first rail nav button (the nav's `pt-4`). */
const RAIL_NAV_PADDING_TOP = 16;

/**
 * Most extension panels the rail shows. Equals `RAIL_PANEL_LIMIT` of the
 * manifest crate, which refuses to enable a fifth one; a profile enabled
 * before that limit keeps its extra panels in the zone's own overflow menu.
 */
export const RAIL_EXTENSION_LIMIT = 4;

/**
 * The extension zone of the rail: ordered by contribution key
 * (`<package id>/<panel id>`), the first {@link RAIL_EXTENSION_LIMIT} on the
 * rail, the rest in the zone's overflow menu. A package cannot pick its spot.
 */
export function railExtensionZone<T extends { key: string }>(
  rows: readonly T[]
): { rail: T[]; overflow: T[] } {
  const sorted = [...rows].sort((a, b) =>
    a.key < b.key ? -1 : a.key > b.key ? 1 : 0
  );
  return {
    rail: sorted.slice(0, RAIL_EXTENSION_LIMIT),
    overflow: sorted.slice(RAIL_EXTENSION_LIMIT),
  };
}

/**
 * How many whole nav buttons fit in `available` px of rail height, so the
 * rail never shows a partial button. The rest go to the More menu.
 */
export const railNavFitCount = (available: number): number => {
  const room = available - RAIL_NAV_PADDING_TOP + RAIL_ITEM_GAP;
  return Math.max(0, Math.floor(room / (RAIL_ITEM_HEIGHT + RAIL_ITEM_GAP)));
};
