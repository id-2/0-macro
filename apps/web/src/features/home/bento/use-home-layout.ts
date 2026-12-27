import { usePreference } from '@app/lib/preferences/use-preference';
import { createMemo, createSignal } from 'solid-js';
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

/**
 * Home's widgets, their order and widths. Arranging works on a draft: `save`
 * keeps it, `cancel` drops it, and leaving Home without saving drops it too.
 */
export function useHomeLayout() {
  const [rawLayout, setRawLayout] = usePreference<HomeLayoutPrefs>(
    HOME_BENTO_PREFS_KEY,
    { default: createDefaultHomeLayout() }
  );
  const [draft, setDraft] = createSignal<HomeWidgetConfig[]>();

  const saved = createMemo(() => normalizeHomeLayout(rawLayout()));
  const layout = createMemo<HomeLayoutPrefs>(() => {
    const widgets = draft();
    return widgets ? { ...saved(), widgets } : saved();
  });
  const visibleWidgets = createMemo(() =>
    layout()
      .widgets.filter((w) => w.enabled)
      .sort((a, b) => a.order - b.order)
  );
  const editing = () => draft() !== undefined;

  const edit = (change: (widgets: HomeWidgetConfig[]) => HomeWidgetConfig[]) =>
    setDraft((widgets) => change(widgets ?? saved().widgets));

  const setWidgetSpan = (id: HomeWidgetId, span: HomeWidgetSpan) =>
    edit((widgets) => widgets.map((w) => (w.id === id ? { ...w, span } : w)));

  const toggleWidget = (id: HomeWidgetId, enabled: boolean) =>
    edit((widgets) =>
      widgets.map((w) => (w.id === id ? { ...w, enabled } : w))
    );

  const reorderWidgets = (sourceId: HomeWidgetId, targetId: HomeWidgetId) =>
    edit((widgets) => reorderWidgetList(widgets, sourceId, targetId));

  const moveWidget = (id: HomeWidgetId, step: -1 | 1) =>
    edit((widgets) => moveWidgetInList(widgets, id, step));

  const toggleDockPanel = (panel: Exclude<HomeDockPanel, 'none'>) => {
    setRawLayout((prev) => {
      const current = normalizeHomeLayout(prev);
      return {
        ...current,
        activeDockPanel: current.activeDockPanel === panel ? 'none' : panel,
      };
    });
  };

  return {
    layout,
    visibleWidgets,
    editing,
    startEditing: () => edit((widgets) => widgets),
    save: () => {
      const widgets = draft();
      if (widgets) setRawLayout({ ...saved(), widgets });
      setDraft(undefined);
    },
    cancel: () => setDraft(undefined),
    /** Puts the default arrangement in the draft, still to be saved. */
    resetDraft: () => setDraft(createDefaultHomeLayout().widgets),
    setWidgetSpan,
    toggleWidget,
    reorderWidgets,
    moveWidget,
    toggleDockPanel,
  };
}
