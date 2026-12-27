import { expect, it, describe } from 'vitest';
import {
  createDefaultHomeLayout,
  fromLayout,
  moveWidgetInList,
  normalizeHomeLayout,
  reorderWidgetList,
  toPlacements,
} from './home-layout';
import type { HomeWidgetConfig, HomeWidgetId } from './types';

const shownIds = (widgets: HomeWidgetConfig[]): HomeWidgetId[] =>
  widgets.filter((w) => w.enabled).map((w) => w.id);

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

it('keeps order and widths over a trip to the server', () => {
  const moved = moveWidgetInList(
    createDefaultHomeLayout().widgets,
    'ask-rox',
    1
  );
  expect(fromLayout({ widgets: toPlacements(moved) })).toEqual(moved);
});
