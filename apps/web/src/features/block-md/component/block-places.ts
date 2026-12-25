import type { BlockViewConfig, BlockViewRow } from './block-views';

export type Place = { lat: number; lng: number };
export type PlacedRow = Place & { row: BlockViewRow };

const PLACE =
  /^([-+]?\d{1,3}(?:\.\d+)?)(?:\s*,\s*|\s+)([-+]?\d{1,3}(?:\.\d+)?)$/;

/** The point a `latitude, longitude` value in decimal degrees names. */
export function parsePlace(value: string | undefined): Place | undefined {
  const match = value?.trim().match(PLACE);
  if (!match) return;
  const lat = Number(match[1]);
  const lng = Number(match[2]);
  if (Math.abs(lat) <= 90 && Math.abs(lng) <= 180) return { lat, lng };
}

/** The location property a map uses: the saved one, else the first the rows
 * have. */
export function viewPlaceField(
  config: Pick<BlockViewConfig, 'place'>,
  fields: readonly string[]
) {
  return config.place || fields[0] || '';
}

/** The rows with a point in a property they store as a location. */
export function placedRows(rows: readonly BlockViewRow[], field: string) {
  return rows.flatMap((row): PlacedRow[] => {
    const place =
      row.fieldTypes?.[field] === 'location'
        ? parsePlace(row.fields[field])
        : undefined;
    return place ? [{ ...place, row }] : [];
  });
}

/** Pins closer than this on screen, in pixels, are shown as one. */
export const PIN_SPACING = 44;
/** The map library's world is this many pixels wide at zoom 0. */
const WORLD = 512;
/** Web Mercator ends here; the poles lie infinitely far away. */
const MAX_LATITUDE = 85.051129;

function worldPoint({ lat, lng }: Place, zoom: number) {
  const scale = WORLD * 2 ** zoom;
  const clamped = Math.max(-MAX_LATITUDE, Math.min(MAX_LATITUDE, lat));
  const sine = Math.sin((clamped * Math.PI) / 180);
  return {
    x: ((lng + 180) / 360) * scale,
    y: (0.5 - Math.log((1 + sine) / (1 - sine)) / (4 * Math.PI)) * scale,
  };
}

/** Points shown as one pin, which stands at the first of them. */
export type Pin = Place & { key: string; members: PlacedRow[] };

/** One pin per group of points that would overlap at `zoom`. */
export function groupPins(points: readonly PlacedRow[], zoom: number): Pin[] {
  type Placed = { pin: Pin; x: number; y: number };
  const cells = new Map<string, Placed[]>();
  const pins: Pin[] = [];
  for (const point of points) {
    const { x, y } = worldPoint(point, zoom);
    const column = Math.floor(x / PIN_SPACING);
    const line = Math.floor(y / PIN_SPACING);
    let near: Placed | undefined;
    for (let dx = -1; dx <= 1 && !near; dx++)
      for (let dy = -1; dy <= 1 && !near; dy++)
        near = cells
          .get(`${column + dx}:${line + dy}`)
          ?.find((at) => Math.hypot(at.x - x, at.y - y) < PIN_SPACING);
    if (near) {
      near.pin.members.push(point);
      continue;
    }
    const pin: Pin = {
      key: point.row.key,
      lat: point.lat,
      lng: point.lng,
      members: [point],
    };
    pins.push(pin);
    const cell = `${column}:${line}`;
    cells.set(cell, [...(cells.get(cell) ?? []), { pin, x, y }]);
  }
  return pins;
}

/** The smallest box around the points: south-west, then north-east. */
export function placeBounds(
  points: readonly Place[]
): [[number, number], [number, number]] {
  let [west, south, east, north] = [180, 90, -180, -90];
  for (const { lat, lng } of points) {
    west = Math.min(west, lng);
    east = Math.max(east, lng);
    south = Math.min(south, lat);
    north = Math.max(north, lat);
  }
  return [
    [west, south],
    [east, north],
  ];
}
