import { makePersistedState } from '@app/lib/persistence';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { createSharedRoot } from '@solid-primitives/rootless';
import { createSignal } from 'solid-js';
import { z } from 'zod';

/** Percent of the standard size, from the loosest rows to the densest. */
export const CONTENT_SCALES = [110, 100, 95, 90, 85, 80] as const;

export type ContentScale = (typeof CONTENT_SCALES)[number];

/** Two steps under the standard size. */
export const DEFAULT_CONTENT_SCALE: ContentScale = 90;

const STORAGE_KEY = 'rox:view:content-scale';

const contentScaleSchema = z.coerce
  .number()
  .pipe(z.literal([...CONTENT_SCALES]));

/** A saved scale, or nothing when it is missing or no longer offered. */
export function parseContentScale(
  saved: string | null
): ContentScale | undefined {
  if (saved === null) return undefined;
  const parsed = contentScaleSchema.safeParse(saved);
  return parsed.success ? parsed.data : undefined;
}

/**
 * How large dense lists, boards and timelines draw, remembered on this device
 * and shared by every split that shows one. Touch keeps the standard size, as
 * its rows are already sized for fingers.
 */
export const useContentScale = createSharedRoot(() => {
  const [saved, setSaved] = makePersistedState(
    createSignal<ContentScale>(DEFAULT_CONTENT_SCALE),
    {
      storages: {
        restore: () => {
          try {
            return parseContentScale(localStorage.getItem(STORAGE_KEY));
          } catch {
            return undefined;
          }
        },
        write: (value) => {
          try {
            localStorage.setItem(STORAGE_KEY, String(value));
          } catch {
            // Unavailable storage only loses the choice across reloads.
          }
        },
      },
    }
  );
  const scale = () => (isTouchDevice() ? 100 : saved());

  return {
    scale,
    setScale: (value: ContentScale) => setSaved(value),
    /** A pixel size at the current scale, for layouts measured in script. */
    scaled: (pixels: number) => Math.round((pixels * scale()) / 100),
  };
});
