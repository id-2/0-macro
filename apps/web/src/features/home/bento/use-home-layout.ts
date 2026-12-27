import { usePreference } from '@app/lib/preferences/use-preference';
import { createMemo } from 'solid-js';
import type {
  HomeDockPanel,
  HomeLayoutPrefs,
  HomeWidgetConfig,
  HomeWidgetId,
  HomeWidgetSpan,
} from './types';

export const HOME_BENTO_PREFS_KEY = 'macro:home:bento:v1';

export type HomeWidgetMeta = {
  id: HomeWidgetId;
  title: string;
  description: string;
  category: 'core' | 'learning' | 'ops' | 'extra';
  defaultSpan: HomeWidgetSpan;
  defaultEnabled: boolean;
  allowedSpans: HomeWidgetSpan[];
};

export const HOME_WIDGET_CATALOG: HomeWidgetMeta[] = [
  {
    id: 'mac-status',
    title: 'Статус системы',
    description: 'Сколько агентов работает и обновлены ли списки',
    category: 'core',
    defaultSpan: 'full',
    defaultEnabled: true,
    allowedSpans: ['full'],
  },
  {
    id: 'ask-rox',
    title: 'Спросить Rox',
    description: 'Быстрый запрос агенту',
    category: 'core',
    defaultSpan: '2/3',
    defaultEnabled: true,
    allowedSpans: ['1/2', '2/3', 'full'],
  },
  {
    id: 'recent-sessions',
    title: 'Последние сессии',
    description: 'Семь последних диалогов и сессий агентов',
    category: 'core',
    defaultSpan: '1/3',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', 'full'],
  },
  {
    id: 'shortcuts',
    title: 'Шорткаты',
    description: 'Шпаргалка горячих клавиш в две колонки',
    category: 'learning',
    defaultSpan: '1/3',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', '2/3'],
  },
  {
    id: 'video-lessons',
    title: 'Видеоуроки',
    description: 'Короткие ролики о возможностях Rox',
    category: 'learning',
    defaultSpan: '2/3',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', '2/3'],
  },
  {
    id: 'drive-pinned',
    title: 'Диск · недавние',
    description: 'Документы, которые менялись последними',
    category: 'ops',
    defaultSpan: '1/2',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
  {
    id: 'team-chats',
    title: 'Чаты команды',
    description: 'Каналы с последней активностью',
    category: 'ops',
    defaultSpan: '1/2',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
  {
    id: 'my-tasks',
    title: 'Задачи · недавние',
    description: 'Задачи, которые менялись последними',
    category: 'ops',
    defaultSpan: '1/2',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
  {
    id: 'agents-mail',
    title: 'Агенты и почта',
    description: 'Последние сессии агентов и письма',
    category: 'ops',
    defaultSpan: '1/2',
    defaultEnabled: true,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
  {
    id: 'pinned-bases',
    title: 'Базы · недавние',
    description: 'Базы данных, которые менялись последними',
    category: 'extra',
    defaultSpan: '1/3',
    defaultEnabled: false,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
  {
    id: 'crm-pipeline',
    title: 'CRM · недавние',
    description: 'Последние компании и контакты',
    category: 'extra',
    defaultSpan: '1/3',
    defaultEnabled: false,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
  {
    id: 'today-calendar',
    title: 'Встречи и звонки · недавние',
    description: 'Встречи и звонки, которые менялись последними',
    category: 'extra',
    defaultSpan: '1/3',
    defaultEnabled: false,
    allowedSpans: ['1/3', '1/2', '2/3', 'full'],
  },
];

export const HOME_WIDGET_META_MAP: Record<HomeWidgetId, HomeWidgetMeta> =
  Object.fromEntries(
    HOME_WIDGET_CATALOG.map((meta) => [meta.id, meta])
  ) as Record<HomeWidgetId, HomeWidgetMeta>;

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
    showNewsToggle: true,
    showActivityToggle: true,
  };
}

export const DEFAULT_HOME_LAYOUT: HomeLayoutPrefs = createDefaultHomeLayout();

const VALID_SPANS = new Set<HomeWidgetSpan>(['1/3', '1/2', '2/3', 'full']);
const VALID_DOCK_PANELS = new Set<HomeDockPanel>(['none', 'news', 'activity']);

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
    showNewsToggle:
      typeof raw.showNewsToggle === 'boolean' ? raw.showNewsToggle : true,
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

export function useHomeLayout() {
  const [rawLayout, setRawLayout] = usePreference<HomeLayoutPrefs>(
    HOME_BENTO_PREFS_KEY,
    { default: createDefaultHomeLayout() }
  );

  const layout = createMemo(() => normalizeHomeLayout(rawLayout()));

  const visibleWidgets = createMemo(() =>
    layout()
      .widgets.filter((w) => w.enabled)
      .sort((a, b) => a.order - b.order)
  );

  const update = (updater: (current: HomeLayoutPrefs) => HomeLayoutPrefs) => {
    setRawLayout((prev) => updater(normalizeHomeLayout(prev)));
  };

  const setWidgetSpan = (id: HomeWidgetId, span: HomeWidgetSpan) => {
    update((current) => ({
      ...current,
      widgets: current.widgets.map((w) => (w.id === id ? { ...w, span } : w)),
    }));
  };

  const toggleWidget = (id: HomeWidgetId, enabled?: boolean) => {
    update((current) => ({
      ...current,
      widgets: current.widgets.map((w) =>
        w.id === id
          ? {
              ...w,
              enabled: typeof enabled === 'boolean' ? enabled : !w.enabled,
            }
          : w
      ),
    }));
  };

  const reorderWidgets = (sourceId: HomeWidgetId, targetId: HomeWidgetId) => {
    update((current) => ({
      ...current,
      widgets: reorderWidgetList(current.widgets, sourceId, targetId),
    }));
  };

  const setActiveDockPanel = (activeDockPanel: HomeDockPanel) => {
    update((current) => ({ ...current, activeDockPanel }));
  };

  const toggleDockPanel = (panel: Exclude<HomeDockPanel, 'none'>) => {
    update((current) => ({
      ...current,
      activeDockPanel: current.activeDockPanel === panel ? 'none' : panel,
    }));
  };

  const resetLayout = () => {
    setRawLayout(createDefaultHomeLayout());
  };

  return {
    layout,
    visibleWidgets,
    setWidgetSpan,
    toggleWidget,
    reorderWidgets,
    setActiveDockPanel,
    toggleDockPanel,
    resetLayout,
  };
}
