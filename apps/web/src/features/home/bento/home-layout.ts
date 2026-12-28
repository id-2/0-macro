import type {
  HomeLayout,
  HomeWidgetPlacement,
} from '@service-auth/generated/schemas';
import {
  HOME_WIDGET_CATALOG,
  HOME_WIDGET_META_MAP,
} from './home-widget-catalog';
import type {
  HomeDockPanel,
  HomeLayoutPrefs,
  HomeWidgetConfig,
  HomeWidgetId,
  HomeWidgetSpan,
} from './types';

export const HOME_BENTO_PREFS_KEY = 'macro:home:bento:v1';

export function createDefaultHomeLayout(): HomeLayoutPrefs {
  return {
    version: 1,
    widgets: HOME_WIDGET_CATALOG.map((meta, index) => ({
      id: meta.id,
      enabled: meta.defaultEnabled,
      order: index,
      span: meta.defaultSpan,
    })),
    activeDockPanel: 'none',
    showActivityToggle: true,
    synced: false,
  };
}

const VALID_SPANS = new Set<HomeWidgetSpan>(['1/3', '1/2', '2/3', 'full']);
const VALID_DOCK_PANELS = new Set<HomeDockPanel>(['none', 'activity']);

/** Merge saved or partial layout prefs with defaults so every widget ID is present once. */
export function normalizeHomeLayout(
  raw?: Partial<HomeLayoutPrefs> | null
): HomeLayoutPrefs {
  const defaults = createDefaultHomeLayout();
  if (!raw || typeof raw !== 'object') return defaults;

  const savedById = new Map<HomeWidgetId, Partial<HomeWidgetConfig>>();
  if (Array.isArray(raw.widgets)) {
    for (const item of raw.widgets) {
      if (
        item &&
        typeof item.id === 'string' &&
        item.id in HOME_WIDGET_META_MAP
      ) {
        savedById.set(item.id as HomeWidgetId, item);
      }
    }
  }

  const widgets: HomeWidgetConfig[] = defaults.widgets.map((def, idx) => {
    const saved = savedById.get(def.id);
    if (!saved) return def;
    const span =
      saved.span && VALID_SPANS.has(saved.span) ? saved.span : def.span;
    return {
      id: def.id,
      enabled: typeof saved.enabled === 'boolean' ? saved.enabled : def.enabled,
      order:
        typeof saved.order === 'number' && Number.isFinite(saved.order)
          ? saved.order
          : idx,
      span,
    };
  });

  widgets.sort((a, b) => a.order - b.order);
  const reindexed = widgets.map((w, order) => ({ ...w, order }));

  const activeDockPanel =
    raw.activeDockPanel && VALID_DOCK_PANELS.has(raw.activeDockPanel)
      ? raw.activeDockPanel
      : 'none';

  return {
    version: 1,
    widgets: reindexed,
    activeDockPanel,
    showActivityToggle:
      typeof raw.showActivityToggle === 'boolean'
        ? raw.showActivityToggle
        : true,
    synced: raw.synced === true,
  };
}

export function reorderWidgetList(
  widgets: HomeWidgetConfig[],
  sourceId: HomeWidgetId,
  targetId: HomeWidgetId
): HomeWidgetConfig[] {
  if (sourceId === targetId) return widgets;
  const sorted = [...widgets].sort((a, b) => a.order - b.order);
  const sourceIndex = sorted.findIndex((w) => w.id === sourceId);
  const targetIndex = sorted.findIndex((w) => w.id === targetId);
  if (sourceIndex === -1 || targetIndex === -1) return widgets;

  const [moved] = sorted.splice(sourceIndex, 1);
  if (!moved) return widgets;
  sorted.splice(targetIndex, 0, moved);
  return sorted.map((w, order) => ({ ...w, order }));
}

/** Moves a shown widget by `step` places among the shown ones. */
export function moveWidgetInList(
  widgets: HomeWidgetConfig[],
  id: HomeWidgetId,
  step: -1 | 1
): HomeWidgetConfig[] {
  const shown = widgets
    .filter((w) => w.enabled)
    .sort((a, b) => a.order - b.order);
  const target = shown[shown.findIndex((w) => w.id === id) + step];
  if (!shown.some((w) => w.id === id) || !target) return widgets;
  return reorderWidgetList(widgets, id, target.id);
}

/** Widgets as the server keeps them: their place in the list is their order. */
export function toPlacements(
  widgets: readonly HomeWidgetConfig[]
): HomeWidgetPlacement[] {
  return [...widgets]
    .sort((a, b) => a.order - b.order)
    .map(({ id, enabled, span }) => ({ id, enabled, span }));
}

/** A server layout with every widget this app knows, unknown ones left out. */
export function fromLayout(layout: HomeLayout): HomeWidgetConfig[] {
  const named = new Set<string>(layout.widgets.map(({ id }) => id));
  // An agent that adds a widget to the standard layout saves only that widget:
  // it goes after the standard ones.
  const first = HOME_WIDGET_CATALOG.some(
    ({ id, defaultEnabled }) => defaultEnabled && named.has(id)
  )
    ? 0
    : HOME_WIDGET_CATALOG.length;
  return normalizeHomeLayout({
    widgets: layout.widgets.map((widget, index) => ({
      ...widget,
      id: widget.id as HomeWidgetId,
      order: first + index,
    })),
  }).widgets;
}

export function sameWidgets(
  a: readonly HomeWidgetConfig[],
  b: readonly HomeWidgetConfig[]
): boolean {
  return JSON.stringify(toPlacements(a)) === JSON.stringify(toPlacements(b));
}

/**
 * The arrangement this browser kept before the server did. An untouched one
 * is nobody's choice, and a synced one is a copy of what the server has.
 */
export function layoutOnlyInThisBrowser(): HomeWidgetPlacement[] | undefined {
  const raw = localStorage.getItem(HOME_BENTO_PREFS_KEY);
  if (!raw) return undefined;
  try {
    const { synced, widgets } = normalizeHomeLayout(JSON.parse(raw));
    if (synced || sameWidgets(widgets, createDefaultHomeLayout().widgets))
      return undefined;
    return toPlacements(widgets);
  } catch {
    return undefined;
  }
}
