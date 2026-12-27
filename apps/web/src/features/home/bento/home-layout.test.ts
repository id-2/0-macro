import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it } from 'vitest';
import type { HomeWidgetConfig, HomeWidgetId } from './types';
import {
  createDefaultHomeLayout,
  HOME_BENTO_PREFS_KEY,
  moveWidgetInList,
  normalizeHomeLayout,
  reorderWidgetList,
  useHomeLayout,
} from './use-home-layout';

afterEach(() => localStorage.clear());

const savedWidgets = (): HomeWidgetConfig[] | undefined => {
  const raw = localStorage.getItem(HOME_BENTO_PREFS_KEY);
  return raw ? JSON.parse(raw).widgets : undefined;
};

const shownIds = (widgets: HomeWidgetConfig[]): HomeWidgetId[] =>
  widgets.filter((w) => w.enabled).map((w) => w.id);

describe('useHomeLayout', () => {
  it('keeps an arrangement only once it is saved', () => {
    createRoot((dispose) => {
      const home = useHomeLayout();
      home.startEditing();
      home.setWidgetSpan('ask-rox', 'full');
      home.toggleWidget('pinned-bases', true);
      home.reorderWidgets('recent-sessions', 'ask-rox');
      expect(savedWidgets()).toBeUndefined();

      home.save();
      expect(home.editing()).toBe(false);
      const saved = savedWidgets() ?? [];
      const byId = (id: HomeWidgetId) => saved.find((w) => w.id === id);
      expect(byId('ask-rox')?.span).toBe('full');
      expect(byId('pinned-bases')?.enabled).toBe(true);
      expect(byId('recent-sessions')?.order).toBeLessThan(
        byId('ask-rox')?.order ?? 0
      );
      dispose();
    });
  });

  it('drops an arrangement that is cancelled', () => {
    createRoot((dispose) => {
      const home = useHomeLayout();
      const before = home.visibleWidgets();
      home.startEditing();
      home.moveWidget('ask-rox', 1);
      home.toggleWidget('my-tasks', false);
      expect(home.visibleWidgets()).not.toEqual(before);

      home.cancel();
      expect(home.visibleWidgets()).toEqual(before);
      expect(savedWidgets()).toBeUndefined();
      dispose();
    });
  });

  it('lets a restored default still be cancelled', () => {
    createRoot((dispose) => {
      const home = useHomeLayout();
      home.toggleWidget('my-tasks', false);
      home.save();

      home.startEditing();
      home.resetDraft();
      expect(shownIds(home.layout().widgets)).toContain('my-tasks');
      home.cancel();
      expect(shownIds(home.layout().widgets)).not.toContain('my-tasks');
      dispose();
    });
  });

  it('leaves the draft alone when the activity panel opens', () => {
    createRoot((dispose) => {
      const home = useHomeLayout();
      home.toggleWidget('my-tasks', false);
      home.toggleDockPanel('activity');
      expect(home.layout().activeDockPanel).toBe('activity');
      expect(home.editing()).toBe(true);
      expect(shownIds(savedWidgets() ?? [])).toContain('my-tasks');
      dispose();
    });
  });
});

describe('widget order', () => {
  const widgets = createDefaultHomeLayout().widgets;

  it('steps over hidden widgets, one shown place at a time', () => {
    const hidden = widgets.map((w) =>
      w.id === 'recent-sessions' ? { ...w, enabled: false } : w
    );
    const moved = moveWidgetInList(hidden, 'my-tasks', -1);
    expect(shownIds(moved).slice(0, 3)).toEqual([
      'mac-status',
      'my-tasks',
      'ask-rox',
    ]);
    expect(moved).toHaveLength(widgets.length);
  });

  it('stays put at either end', () => {
    const shown = shownIds(widgets);
    expect(moveWidgetInList(widgets, shown[0]!, -1)).toEqual(widgets);
    expect(moveWidgetInList(widgets, shown.at(-1)!, 1)).toEqual(widgets);
  });

  it('keeps every widget when one is dropped on another', () => {
    const reordered = reorderWidgetList(widgets, 'my-tasks', 'ask-rox');
    expect(new Set(reordered.map((w) => w.id))).toEqual(
      new Set(widgets.map((w) => w.id))
    );
    expect(reordered.map((w) => w.order)).toEqual(widgets.map((w) => w.order));
  });
});

it('drops a saved widget or side panel that no longer exists', () => {
  const layout = normalizeHomeLayout(
    JSON.parse(
      '{"version":1,"activeDockPanel":"news","widgets":[{"id":"passwords-quick","enabled":true,"order":0,"span":"1/3"}]}'
    )
  );
  expect(layout.widgets.map((w) => w.id)).toEqual(
    createDefaultHomeLayout().widgets.map((w) => w.id)
  );
  expect(layout.activeDockPanel).toBe('none');
});
