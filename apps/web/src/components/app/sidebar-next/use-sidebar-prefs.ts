import { createAssertedContextProvider } from '@core/context/createContext';
import { createSignal, onMount } from 'solid-js';

const STORAGE_KEY = 'macro:sidebar:prefs';
const LEGACY_PINNED_KEY = 'macro:sidebar:pinned-items';

/** Items hidden from the rail by default (reachable via the More menu). */
export const DEFAULT_HIDDEN_IDS = [
  'calls',
  'reviews',
  'booking-links',
  'activity',
] as const;

export type SidebarPosition = 'left' | 'top';
export type SidebarDensity = 'A' | 'B' | 'C' | 'D' | 'E';
export type SidebarIconSet = 'phosphor' | 'rune';

export type SidebarPrefs = {
  /** Item ids hidden from the outer rail. */
  hidden: Set<string>;
  /** Custom rail order. Missing ids fall back to the default catalog order. */
  order: string[];
  /** Rail placement: left vertical rail or top horizontal navigation bar. */
  position: SidebarPosition;
  /** Compactness density preset (A comfort -> E icon-only). */
  density: SidebarDensity;
  /** Navigation glyph library. */
  iconSet: SidebarIconSet;
};

type StoredPrefs = {
  version?: 1 | 2 | 3;
  hidden?: string[];
  order?: string[];
  position?: SidebarPosition;
  density?: SidebarDensity;
  iconSet?: SidebarIconSet;
};

const VALID_POSITIONS = new Set<SidebarPosition>(['left', 'top']);
const VALID_DENSITIES = new Set<SidebarDensity>(['A', 'B', 'C', 'D', 'E']);
const VALID_ICON_SETS = new Set<SidebarIconSet>(['phosphor', 'rune']);

function defaultPrefs(): SidebarPrefs {
  return {
    hidden: new Set(DEFAULT_HIDDEN_IDS),
    order: [],
    position: 'left',
    density: 'C',
    iconSet: 'phosphor',
  };
}

/**
 * The saved preferences, read from this device's storage. The app reads them
 * outside the sidebar too, to find the default page.
 */
export function loadSidebarPrefs(): SidebarPrefs {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const parsed = JSON.parse(stored) as StoredPrefs;
      const hidden = [...(parsed.hidden ?? [])];
      // Scheduling was previously More-only, before it became customizable.
      if (parsed.version === undefined && !hidden.includes('booking-links')) {
        hidden.push('booking-links');
      }
      // Activity joined the rail after version 1; start it in More.
      if ((parsed.version ?? 0) < 2 && !hidden.includes('activity')) {
        hidden.push('activity');
      }
      return {
        hidden: new Set(hidden),
        order: Array.isArray(parsed.order) ? parsed.order : [],
        position:
          parsed.position && VALID_POSITIONS.has(parsed.position)
            ? parsed.position
            : 'left',
        density:
          parsed.density && VALID_DENSITIES.has(parsed.density)
            ? parsed.density
            : 'C',
        iconSet:
          parsed.iconSet && VALID_ICON_SETS.has(parsed.iconSet)
            ? parsed.iconSet
            : 'phosphor',
      };
    }

    // Migrate the short-lived pinned-items key (calls/reviews only).
    const legacy = localStorage.getItem(LEGACY_PINNED_KEY);
    if (legacy) {
      const pinned = JSON.parse(legacy);
      if (Array.isArray(pinned)) {
        const pinnedSet = new Set(pinned as string[]);
        const hidden = DEFAULT_HIDDEN_IDS.filter((id) => !pinnedSet.has(id));
        localStorage.removeItem(LEGACY_PINNED_KEY);
        const prefs: SidebarPrefs = {
          hidden: new Set(hidden),
          order: [] as string[],
          position: 'left',
          density: 'C',
          iconSet: 'phosphor',
        };
        savePrefs(prefs);
        return prefs;
      }
    }
  } catch {
    // Ignore parse errors
  }
  return defaultPrefs();
}

function savePrefs(prefs: SidebarPrefs): void {
  try {
    const payload: StoredPrefs = {
      version: 3,
      hidden: [...prefs.hidden].filter((id) => id !== 'home'),
      order: prefs.order,
      position: prefs.position,
      density: prefs.density,
      iconSet: prefs.iconSet,
    };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
  } catch {
    // Ignore storage errors
  }
}

function createSidebarPrefsStore() {
  const [prefs, setPrefs] = createSignal<SidebarPrefs>(defaultPrefs());
  onMount(() => setPrefs(loadSidebarPrefs()));

  function updatePrefs(mutator: (current: SidebarPrefs) => SidebarPrefs): void {
    setPrefs((current) => {
      const next = mutator(current);
      savePrefs(next);
      return next;
    });
  }

  /** Hide an item from the outer rail (Home is ignored). */
  function hideSidebarItem(itemId: string): void {
    if (itemId === 'home') return;
    updatePrefs((current) => {
      const hidden = new Set(current.hidden);
      hidden.add(itemId);
      return { ...current, hidden };
    });
  }

  /** Show an item on the outer rail. */
  function showSidebarItem(itemId: string): void {
    updatePrefs((current) => {
      const hidden = new Set(current.hidden);
      hidden.delete(itemId);
      return { ...current, hidden };
    });
  }

  /** Toggle whether an item is visible on the outer rail. */
  function setSidebarItemVisible(itemId: string, visible: boolean): void {
    if (visible) showSidebarItem(itemId);
    else hideSidebarItem(itemId);
  }

  /**
   * Reorder items by moving the item at `fromIndex` to `toIndex`.
   * Home stays pinned at index 0 when present.
   */
  function reorderSidebarItems(
    fromIndex: number,
    toIndex: number,
    orderIds: readonly string[]
  ): void {
    if (fromIndex === toIndex) return;
    if (fromIndex < 0 || toIndex < 0) return;
    if (fromIndex >= orderIds.length || toIndex >= orderIds.length) return;

    const nextOrder = [...orderIds];
    const [removed] = nextOrder.splice(fromIndex, 1);
    if (removed === 'home') return;
    nextOrder.splice(toIndex, 0, removed);

    // Keep Home first if it was in the list.
    const homeIndex = nextOrder.indexOf('home');
    if (homeIndex > 0) {
      nextOrder.splice(homeIndex, 1);
      nextOrder.unshift('home');
    }

    updatePrefs((current) => ({ ...current, order: nextOrder }));
  }

  function setSidebarPosition(position: SidebarPosition): void {
    updatePrefs((current) => ({ ...current, position }));
  }

  function setSidebarDensity(density: SidebarDensity): void {
    updatePrefs((current) => ({ ...current, density }));
  }

  function setSidebarIconSet(iconSet: SidebarIconSet): void {
    updatePrefs((current) => ({ ...current, iconSet }));
  }

  return {
    prefs,
    hideSidebarItem,
    setSidebarItemVisible,
    reorderSidebarItems,
    setSidebarPosition,
    setSidebarDensity,
    setSidebarIconSet,
  };
}

export type SidebarPrefsContextValue = ReturnType<
  typeof createSidebarPrefsStore
>;

export const [SidebarPrefsProvider, useSidebarPrefs] =
  createAssertedContextProvider('SidebarPrefs', createSidebarPrefsStore);

/**
 * Returns the nearest `<SidebarPrefsProvider>` value, or creates a standalone
 * persisted store when rendered outside the provider (e.g. mobile settings
 * dialogs or isolated unit tests).
 */
export function useSidebarPrefsOrFallback(): SidebarPrefsContextValue {
  try {
    return useSidebarPrefs();
  } catch {
    return createSidebarPrefsStore();
  }
}
