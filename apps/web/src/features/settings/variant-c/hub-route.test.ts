import {
  createMemoryPaneStore,
  createSolidRouterHistory,
  createSplitRouter,
  routeParams,
  type SplitRoutes,
} from '@app/lib/split-router';
import { createFakeSolidRouter } from '@app/lib/split-router/tests/fake-solid-router';
import { createTestPolicy } from '@app/lib/split-router/tests/fixtures';
import { appRoute, settingsRoute } from '@app/routes/routes';
import { createAppSplitRouterMiddleware } from '@components/app/split-layout/split-router/app-middleware';
import { settingsSlugToTab } from '@core/constant/settingsTabsConfig';
import { createRoot } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { hubSubTabToLegacyTab, SETTINGS_HUB_ITEMS } from './hub-config';
import {
  routedHubTarget,
  settingsHubPath,
  settingsHubSearch,
} from './hub-route';

vi.mock('@service-storage/websocket', () => ({
  storageWS: { reconnectIfDisconnected: vi.fn() },
  createWebSocketJob: vi.fn(),
}));
vi.mock('@service-connection/websocket', () => ({
  ws: { addEventListener: vi.fn(), send: vi.fn() },
  state: () => 'closed',
  createConnectionBlockWebsocketEffect: vi.fn(),
  createConnectionWebsocketEffect: vi.fn(),
}));

const routes = {
  definitions: [{ ...appRoute, children: [settingsRoute] }],
  defaultRoute: () => ({
    matches: [
      { id: appRoute.id, params: {} },
      { id: settingsRoute.id, params: { tab: 'account' } },
    ],
  }),
} satisfies SplitRoutes;

let cleanup: (() => void) | undefined;
beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  cleanup?.();
  vi.useRealTimers();
});

/** The production route and middleware over a URL, read back as Settings does. */
async function openSettingsAt(url: string) {
  const solid = createFakeSolidRouter(`/app${url}`);
  const router = createRoot((dispose) => {
    const created = createSplitRouter({
      routes,
      history: () =>
        createSolidRouterHistory({
          location: solid.location,
          navigate: solid.navigate,
          base: '/app',
        }),
      paneStore: createMemoryPaneStore(),
      policy: createTestPolicy().policy,
      middleware: createAppSplitRouterMiddleware({
        isTouchDevice: () => false,
      }),
    });
    cleanup = () => {
      created.dispose();
      dispose();
    };
    return created;
  });
  await router.settled();

  const pane = router.panes()[0]!;
  // The history adapter writes the URL in the next task.
  const go = async (to: string | -1 | 1) => {
    await (typeof to === 'string'
      ? router.navigatePane(pane, to)
      : router.navigatePane(pane, to));
    vi.runAllTimers();
  };
  return {
    shown: () => {
      const { route, search } = router.entry(pane)!.location;
      const slug = routeParams(route).tab as string;
      const section = search?.[settingsHubSearch.namespace]?.tab?.[0];
      return routedHubTarget(settingsSlugToTab(slug)!, section);
    },
    url: () => solid.landed(),
    open: (path: string) => go(path),
    back: () => go(-1),
    forward: () => go(1),
  };
}

const SECTIONS = SETTINGS_HUB_ITEMS.flatMap((hub) =>
  hub.subTabs.map((subTab) => ({ hub: hub.id, subTab: subTab.id }))
);

describe('settings hub sections in the URL', () => {
  it.each(SECTIONS)(
    'opens $hub/$subTab from a click and from its own URL',
    async ({ hub, subTab }) => {
      const settings = await openSettingsAt('/settings/account');
      await settings.open(
        settingsHubPath(hub, hubSubTabToLegacyTab(hub, subTab), subTab)
      );
      expect(settings.shown()).toEqual({ hub, subTab });

      const copied = settings.url().replace(/^\/app/, '');
      cleanup?.();
      expect((await openSettingsAt(copied)).shown()).toEqual({ hub, subTab });
    }
  );

  it('returns to the section shown before', async () => {
    const settings = await openSettingsAt('/settings/connections');
    await settings.open(settingsHubPath('integrations', 'Bots', 'bots'));
    await settings.open(settingsHubPath('integrations', 'Agent', 'mcp'));
    await settings.back();
    expect(settings.shown().subTab).toBe('bots');
    await settings.back();
    expect(settings.shown().subTab).toBe('catalog');
    await settings.forward();
    expect(settings.shown().subTab).toBe('bots');
  });

  it('steps through sections that share one page', async () => {
    const settings = await openSettingsAt('/settings/appearance');
    await settings.open(
      settingsHubPath('appearance', 'Appearance', 'navigation')
    );
    await settings.open(
      settingsHubPath('appearance', 'Appearance', 'quickbars')
    );
    await settings.back();
    expect(settings.shown().subTab).toBe('navigation');
    await settings.back();
    expect(settings.shown().subTab).toBe('themes');
  });

  it('drops a section left over from the page before', async () => {
    const settings = await openSettingsAt('/settings/connections');
    await settings.open(settingsHubPath('integrations', 'Bots', 'bots'));
    await settings.open('/settings/connections');
    expect(settings.shown().subTab).toBe('catalog');
  });

  it('opens old unprefixed links and stops them from overriding a later click', async () => {
    const settings = await openSettingsAt(
      '/settings/integrations?tab=extensions'
    );
    expect(settings.shown().subTab).toBe('extensions');
    await settings.open(settingsHubPath('integrations', 'API Keys', 'keys'));
    expect(settings.shown().subTab).toBe('keys');
    expect(settings.url()).not.toMatch(/[?&]tab=/);
  });

  it.each([
    '/settings/communications?tab=rox-mail',
    '/settings/email?tab=rox-mail',
    '/settings/email?s0.settings.tab=rox-mail',
    '/settings/communications?s0.settings.tab=rox-mail',
  ])('opens the Rox mailbox section from %s', async (url) => {
    expect((await openSettingsAt(url)).shown()).toEqual({
      hub: 'communications',
      subTab: 'rox-mail',
    });
  });

  it('ignores an unknown section in an old link', async () => {
    const settings = await openSettingsAt('/settings/integrations?tab=nope');
    expect(settings.shown()).toEqual({
      hub: 'integrations',
      subTab: 'catalog',
    });
  });

  it('opens a search result in the hub that holds its control', async () => {
    const settings = await openSettingsAt('/settings/account');
    await settings.open(
      settingsHubPath('appearance', 'Calendar', 'navigation')
    );
    expect(settings.shown()).toEqual({
      hub: 'appearance',
      subTab: 'navigation',
    });
  });

  // The regression: what a click used to navigate to.
  it('cannot carry a section in an unprefixed query', async () => {
    const settings = await openSettingsAt('/settings/account');
    await settings.open('/settings/integrations?tab=extensions');
    expect(settings.url()).toBe('/app/settings/integrations');
    expect(settings.shown().subTab).toBe('catalog');
  });
});
