/**
 * Load marks for safe mode's crash loop rule.
 *
 * The host writes a package id to `localStorage` right before it imports and
 * activates that package's chunk, and removes it once the chunk settled and
 * the activation turn ran. A mark that survives to the next start means the
 * load was cut while package code ran. Three such starts in a row turn safe
 * mode on with reason `crash_loop`; the surviving ids become the suspects.
 *
 * Starts cut before any chunk began leave no mark and change nothing. A clean
 * chunk load clears the count. Closing the tab (`pagehide`) and the reload
 * after `vite:preloadError` (a new app version) remove marks, so neither is
 * counted as a cut load.
 */
import type { ExtensionEntry, PackageId } from '../core/types';

/** Ids whose chunk is loading or activating now. */
export const LOADING_KEY = 'rox.extensions.loading';
/** `{ count, suspects }` of cut starts in a row. */
export const CUT_LOADS_KEY = 'rox.extensions.cut-loads';
/** Cut starts in a row that turn safe mode on. */
export const CRASH_LOOP_AFTER = 3;
/** Most suspect ids kept; matches the server's cap. */
const MAX_SUSPECTS = 8;

export type MarkStore = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

export type BootReport = {
  /** Cut starts in a row, this one included. */
  cutLoads: number;
  /** Package ids whose load was cut, sorted. */
  suspects: string[];
  /** Whether safe mode must be entered before any chunk loads. */
  crashLoop: boolean;
};

function readIds(store: MarkStore, key: string): string[] {
  try {
    const value: unknown = JSON.parse(store.getItem(key) ?? '[]');
    return Array.isArray(value)
      ? value.filter((id): id is string => typeof id === 'string')
      : [];
  } catch {
    return [];
  }
}

function readCut(store: MarkStore): { count: number; suspects: string[] } {
  try {
    const value: unknown = JSON.parse(store.getItem(CUT_LOADS_KEY) ?? 'null');
    if (
      value &&
      typeof value === 'object' &&
      'count' in value &&
      typeof value.count === 'number' &&
      'suspects' in value &&
      Array.isArray(value.suspects)
    ) {
      return {
        count: value.count,
        suspects: value.suspects.filter(
          (id: unknown): id is string => typeof id === 'string'
        ),
      };
    }
  } catch {
    // A broken value counts as none.
  }
  return { count: 0, suspects: [] };
}

function safely(write: () => void): void {
  try {
    write();
  } catch {
    // Storage full or blocked: the crash loop rule is best effort.
  }
}

/** Read once at start, before any chunk loads. Surviving marks count as one cut start. */
export function readBoot(store: MarkStore): BootReport {
  const surviving = readIds(store, LOADING_KEY);
  safely(() => store.removeItem(LOADING_KEY));
  const previous = readCut(store);
  if (surviving.length === 0) {
    return {
      cutLoads: previous.count,
      suspects: previous.suspects,
      crashLoop: previous.count >= CRASH_LOOP_AFTER,
    };
  }
  const count = previous.count + 1;
  const suspects = [...new Set([...previous.suspects, ...surviving])]
    .sort()
    .slice(0, MAX_SUSPECTS);
  safely(() =>
    store.setItem(CUT_LOADS_KEY, JSON.stringify({ count, suspects }))
  );
  return { cutLoads: count, suspects, crashLoop: count >= CRASH_LOOP_AFTER };
}

/** Mark `id` as loading. */
export function markLoading(store: MarkStore, id: PackageId): void {
  const ids = readIds(store, LOADING_KEY);
  if (ids.includes(id)) return;
  safely(() => store.setItem(LOADING_KEY, JSON.stringify([...ids, id])));
}

/** Remove the mark of `id`; a clean load also clears the cut count. */
export function clearLoading(
  store: MarkStore,
  id: PackageId,
  clean: boolean
): void {
  const ids = readIds(store, LOADING_KEY).filter((held) => held !== id);
  safely(() => {
    if (ids.length === 0) store.removeItem(LOADING_KEY);
    else store.setItem(LOADING_KEY, JSON.stringify(ids));
    if (clean) store.removeItem(CUT_LOADS_KEY);
  });
}

/** Drop every mark without counting it: tab closed, or a reload for a new app version. */
export function dropMarks(store: MarkStore): void {
  safely(() => store.removeItem(LOADING_KEY));
}

/** Forget the cut count once the server holds the safe mode record. */
export function forgetCutLoads(store: MarkStore): void {
  safely(() => store.removeItem(CUT_LOADS_KEY));
}

/**
 * `entries` whose loaders set a mark before the import and clear it after
 * the chunk settled and the activation turn ran (`afterActivation`).
 */
export function withLoadMarks(
  entries: readonly ExtensionEntry[],
  store: MarkStore,
  afterActivation: (run: () => void) => void = (run) => setTimeout(run, 0)
): ExtensionEntry[] {
  return entries.map((entry) => ({
    ...entry,
    load: async () => {
      markLoading(store, entry.id);
      try {
        const module = await entry.load();
        afterActivation(() => clearLoading(store, entry.id, true));
        return module;
      } catch (error) {
        // A failed import is an error the host reports, not a cut load.
        clearLoading(store, entry.id, false);
        throw error;
      }
    },
  }));
}

/** `?safe=1` unloads packages in this tab only and writes nothing to the server. */
export function tabSafeMode(search: string): boolean {
  return new URLSearchParams(search).get('safe') === '1';
}
