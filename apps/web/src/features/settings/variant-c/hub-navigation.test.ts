import {
  createMemoryHistory,
  createMemoryPaneStore,
  createSplitRouter,
  type Entry,
  routeParams,
  type SplitRoutes,
  takeLast,
} from '@app/lib/split-router';
import { createTestPolicy } from '@app/lib/split-router/tests/fixtures';
import { paneRoute } from '@app/routes/app-route';
import {
  appRoute,
  homeSplitRoute,
  notFoundRoute,
  settingsRoute,
} from '@app/routes/routes';
import type { SettingsTab } from '@core/constant/SettingsState';
import { settingsSlugToTab } from '@core/constant/settingsTabsConfig';
import { describe, expect, it } from 'vitest';
import { settingsHubSearch } from '../settings-hub-search';
import {
  resolveHubSearch,
  SETTINGS_HUB_ITEMS,
  type SettingsHubId,
  settingsHubDestination,
} from './hub-config';
import { tabIndexForKey } from './tab-keys';

const routes: SplitRoutes = {
  definitions: [
    { ...appRoute, children: [homeSplitRoute, settingsRoute, notFoundRoute] },
  ],
  defaultRoute: () => paneRoute({ id: 'view-home', params: {} }),
};

function open(url: string) {
  const history = createMemoryHistory(url);
  const router = createSplitRouter({
    routes,
    history,
    policy: createTestPolicy().policy,
    paneStore: createMemoryPaneStore<Entry>(),
  });
  const pane = () => router.panes()[0]!;
  /** The hub and sub-tab the settings panel shows for the pane's location. */
  const shown = () => {
    const location = router.entry(pane())?.location;
    const params = routeParams<{ tab?: string }>(location?.route);
    const search = location?.search?.[settingsHubSearch.namespace];
    return resolveHubSearch(settingsSlugToTab(params.tab) ?? 'Account', {
      hub: takeLast(search?.hub) ?? '',
      tab: takeLast(search?.tab) ?? '',
    });
  };
  const choose = async (
    hub: SettingsHubId,
    tab: SettingsTab,
    subTab: string
  ) => {
    const { to, search } = settingsHubDestination(hub, tab, subTab);
    await router.navigatePane(pane(), to, { search });
  };
  const currentUrl = () => {
    const { path, search } = history.read();
    return `${path}${search}`;
  };
  return { shown, choose, url: currentUrl };
}

describe('settings hub navigation', () => {
  const subTabs = SETTINGS_HUB_ITEMS.flatMap((hub) =>
    hub.subTabs.map((subTab) => ({
      name: `${hub.id}/${subTab.id}`,
      hub: hub.id,
      tab: subTab.legacyTab,
      subTab: subTab.id,
    }))
  );

  it.each(subTabs)(
    'keeps $name after choosing it and after a reload',
    async ({ hub, tab, subTab }) => {
      const settings = open('/settings/ai');
      await settings.choose(hub, tab, subTab);
      expect(settings.shown()).toEqual({ hub, subTab });
      expect(open(settings.url()).shown()).toEqual({ hub, subTab });
    }
  );

  it("shows a page inside another page's hub, as a search result does", async () => {
    const settings = open('/settings/ai');
    await settings.choose('appearance', 'Calendar', 'navigation');
    expect(settings.shown()).toEqual({
      hub: 'appearance',
      subTab: 'navigation',
    });
  });

  it('opens links made before the sub-tab was kept in the pane', () => {
    const none = { hub: '', tab: '' };
    expect(resolveHubSearch('Agents', none, 'providers')).toEqual({
      hub: 'ai',
      subTab: 'providers',
    });
    expect(resolveHubSearch('Harness', none)).toEqual({
      hub: 'ai',
      subTab: 'machines',
    });
  });

  it('falls back to the page when the search names no real sub-tab', () => {
    expect(resolveHubSearch('Routines', { hub: 'ai', tab: 'nope' })).toEqual({
      hub: 'ai',
      subTab: 'routines',
    });
  });
});

describe('tabIndexForKey', () => {
  it('moves with the arrows and wraps, and jumps with Home and End', () => {
    expect(tabIndexForKey('ArrowRight', 0, 4)).toBe(1);
    expect(tabIndexForKey('ArrowRight', 3, 4)).toBe(0);
    expect(tabIndexForKey('ArrowLeft', 0, 4)).toBe(3);
    expect(tabIndexForKey('Home', 2, 4)).toBe(0);
    expect(tabIndexForKey('End', 1, 4)).toBe(3);
  });

  it('leaves other keys to the page', () => {
    expect(tabIndexForKey('Enter', 1, 4)).toBeUndefined();
    expect(tabIndexForKey('ArrowRight', 0, 0)).toBeUndefined();
  });
});
