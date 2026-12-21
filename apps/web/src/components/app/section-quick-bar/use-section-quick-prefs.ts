import { usePreference } from '@app/preferences/use-preference';
import {
  getAllTilesForSection,
  getDefaultTileIds,
} from './section-quick-registry';
import type {
  QuickActionTile,
  SectionQuickId,
  SectionQuickPrefs,
  SectionQuickStore,
} from './types';

export const SECTION_QUICK_PREFS_KEY = 'macro:section-quick-bar:v1';

const DEFAULT_STORE: SectionQuickStore = {
  version: 1,
  sections: {},
};

function normalizeStore(value: unknown): SectionQuickStore {
  if (
    value &&
    typeof value === 'object' &&
    (value as SectionQuickStore).version === 1 &&
    (value as SectionQuickStore).sections &&
    typeof (value as SectionQuickStore).sections === 'object'
  ) {
    return value as SectionQuickStore;
  }
  return DEFAULT_STORE;
}

export function useSectionQuickPrefs() {
  const [rawStore, setRawStore] = usePreference<SectionQuickStore>(
    SECTION_QUICK_PREFS_KEY,
    { default: DEFAULT_STORE }
  );

  const store = () => normalizeStore(rawStore());

  const getSectionPrefs = (sectionId: SectionQuickId): SectionQuickPrefs => {
    const existing = store().sections[sectionId];
    if (existing) {
      return {
        enabled: existing.enabled !== false,
        tileIds: Array.isArray(existing.tileIds)
          ? existing.tileIds
          : getDefaultTileIds(sectionId),
      };
    }
    return {
      enabled: true,
      tileIds: getDefaultTileIds(sectionId),
    };
  };

  const updateSection = (
    sectionId: SectionQuickId,
    updater: (current: SectionQuickPrefs) => SectionQuickPrefs
  ) => {
    setRawStore((prev) => {
      const currentStore = normalizeStore(prev);
      const currentSection = currentStore.sections[sectionId] ?? {
        enabled: true,
        tileIds: getDefaultTileIds(sectionId),
      };
      return {
        version: 1,
        sections: {
          ...currentStore.sections,
          [sectionId]: updater({
            enabled: currentSection.enabled !== false,
            tileIds: Array.isArray(currentSection.tileIds)
              ? [...currentSection.tileIds]
              : getDefaultTileIds(sectionId),
          }),
        },
      };
    });
  };

  const isSectionEnabled = (sectionId: SectionQuickId): boolean =>
    getSectionPrefs(sectionId).enabled;

  const setSectionEnabled = (sectionId: SectionQuickId, enabled: boolean) => {
    updateSection(sectionId, (current) => ({ ...current, enabled }));
  };

  const getVisibleTiles = (sectionId: SectionQuickId): QuickActionTile[] => {
    const prefs = getSectionPrefs(sectionId);
    const tileMap = new Map(
      getAllTilesForSection(sectionId).map((tile) => [tile.id, tile])
    );
    const visible: QuickActionTile[] = [];
    for (const id of prefs.tileIds) {
      const tile = tileMap.get(id);
      if (tile) visible.push(tile);
    }
    return visible;
  };

  const toggleTile = (sectionId: SectionQuickId, tileId: string) => {
    const validIds = new Set(
      getAllTilesForSection(sectionId).map((tile) => tile.id)
    );
    if (!validIds.has(tileId)) return;
    updateSection(sectionId, (current) => {
      const exists = current.tileIds.includes(tileId);
      const nextTileIds = exists
        ? current.tileIds.filter((id) => id !== tileId)
        : [...current.tileIds, tileId];
      return { ...current, tileIds: nextTileIds };
    });
  };

  const moveTile = (
    sectionId: SectionQuickId,
    tileId: string,
    direction: 'up' | 'down'
  ) => {
    updateSection(sectionId, (current) => {
      const index = current.tileIds.indexOf(tileId);
      if (index === -1) return current;
      const targetIndex = direction === 'up' ? index - 1 : index + 1;
      if (targetIndex < 0 || targetIndex >= current.tileIds.length) {
        return current;
      }
      const nextTileIds = [...current.tileIds];
      const [moved] = nextTileIds.splice(index, 1);
      if (!moved) return current;
      nextTileIds.splice(targetIndex, 0, moved);
      return { ...current, tileIds: nextTileIds };
    });
  };

  const resetSection = (sectionId: SectionQuickId) => {
    setRawStore((prev) => {
      const currentStore = normalizeStore(prev);
      const nextSections = { ...currentStore.sections };
      delete nextSections[sectionId];
      return {
        version: 1,
        sections: nextSections,
      };
    });
  };

  const resetAll = () => {
    setRawStore({ version: 1, sections: {} });
  };

  return {
    store,
    getSectionPrefs,
    isSectionEnabled,
    setSectionEnabled,
    getVisibleTiles,
    toggleTile,
    moveTile,
    resetSection,
    resetAll,
  };
}
