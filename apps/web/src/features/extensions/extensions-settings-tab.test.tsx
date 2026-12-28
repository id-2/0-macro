import type { EffectiveSetState } from '@app/lib/extension-host/context/contracts';
import { ExtensionHostContextProvider } from '@app/lib/extension-host/context/extension-host-context';
import type { HostManifest } from '@app/lib/extension-host/core/types';
import { HOTKEY_COMMAND_SINK } from '@app/lib/extension-host/hotkey-command-sink';
import { createExtensionHost } from '@app/lib/extension-host/primitives/host';
import { setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createRoot, createSignal } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ExtensionsSettingsTab } from './extensions-settings-tab';
import { createFakeBots } from './tests/fake-bots';
import { createFakeExtensionsService } from './tests/fake-source';
import { AGENT_GRAPH_ID, installState } from './tests/fixtures';

const mocks = vi.hoisted(() => ({
  service: null as ReturnType<typeof createFakeExtensionsService> | null,
  selectTab: vi.fn(),
  closeSettings: vi.fn(),
  openWithSplit: vi.fn(),
}));

vi.mock('@core/mobile/isTouchDevice', () => ({ isTouchDevice: () => true }));
// No Posthog provider in tests: flagged surfaces stay off.
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => false,
}));
vi.mock('@queries/extensions/effective-set', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useExtensionEffectiveSetQuery: () => ({ data: undefined }),
}));
vi.mock('@core/constant/SettingsState', () => ({
  useSettingsState: () => ({
    selectTab: mocks.selectTab,
    closeSettings: mocks.closeSettings,
  }),
}));
vi.mock('@app/signal/splitLayout', () => ({
  globalSplitManager: () => ({
    openWithSplit: mocks.openWithSplit,
    returnFocus: vi.fn(),
  }),
}));
vi.mock('@core/util/platform', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  getPlatform: () => 'web',
}));
vi.mock('@queries/extensions/client', () => ({
  extensionsClient: {},
  documentStorageTransport: vi.fn(),
}));
vi.mock('@app/features/bot-profile/open-bot-profile', () => ({
  useOpenBotProfile: () => vi.fn(),
}));
vi.mock('@app/features/agent-dms/open-agent-dm', () => ({
  useOpenAgentDm: () => ({ open: vi.fn(), pending: () => false }),
}));
vi.mock('./queries/bots', () => ({
  createBotsSource: () => createFakeBots().bots,
}));
vi.mock('./queries/source', () => ({
  createExtensionsSource: () => mocks.service!.source,
}));

beforeEach(() => {
  mocks.service = createFakeExtensionsService();
  setInterfaceLanguage('en');
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    }
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('ExtensionsSettingsTab on touch devices outside SplitPanel', () => {
  it('renders cleanly inside MobileSettingsSheet without SplitPanel, exposes main/h1, clears search on Escape, and navigates card/Back', async () => {
    render(() => <ExtensionsSettingsTab />);

    expect(screen.getByRole('main')).toBeTruthy();
    expect(
      screen.getByRole('heading', { level: 1, name: 'Extensions' })
    ).toBeTruthy();

    const searchBox = screen.getByRole('searchbox', {
      name: 'Search extensions',
    });
    fireEvent.input(searchBox, { target: { value: 'граф' } });
    await waitFor(() =>
      expect(screen.getAllByTestId('extension-tile')).toHaveLength(1)
    );

    fireEvent.keyDown(searchBox, { key: 'Escape' });
    await waitFor(() =>
      expect(screen.getAllByTestId('extension-tile')).toHaveLength(2)
    );

    const tileLink = screen.getByRole('link', { name: 'Agent Graph' });
    fireEvent.click(tileLink);

    const cardHeading = await screen.findByRole('heading', {
      level: 1,
      name: 'Agent Graph',
    });
    expect(cardHeading.tabIndex).toBe(-1);
    await waitFor(() => expect(document.activeElement).toBe(cardHeading));

    const backButton = screen.getByRole('button', { name: 'Back' });
    fireEvent.click(backButton);

    await waitFor(() =>
      expect(
        screen.getByRole('heading', { level: 1, name: 'Extensions' })
      ).toBeTruthy()
    );
  });

  it('launches workspace panel and closes Settings when clicking Open on an active extension', async () => {
    mocks.service = createFakeExtensionsService({
      'p-personal': {
        [AGENT_GRAPH_ID]: installState({ enabled: true }),
      },
    });
    const manifest: HostManifest = {
      manifestVersion: '0.1',
      id: AGENT_GRAPH_ID,
      publisher: { id: 'rox', name: 'Rox' },
      version: '1.2.0',
      display: { nameKey: 'card_name', summaryKey: 's', descriptionKey: 'd' },
      listing: {
        firstRun: {
          labelKey: 'listing_first_run',
          panel: 'agent-graph-overview',
        },
      },
      compatibility: {
        rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
        sdk: { min: '0.1.0', below: '0.2.0' },
      },
      platforms: ['web'],
      locales: { namespace: 'extAgentGraph', supported: ['en', 'ru'] },
      contributions: [
        {
          kind: 'panel',
          id: 'agent-graph-overview',
          titleKey: 'panel_overview',
          placement: 'rail',
          icon: 'git-fork',
          handler: 'overviewPanel',
        },
      ],
      permissions: [],
      license: 'MIT',
      source: { kind: 'original' },
    };
    const [effectiveSet] = createSignal<EffectiveSetState>({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p-personal' },
        packages: [
          {
            id: AGENT_GRAPH_ID,
            version: '1.2.0',
            installId: 'i1',
            grantedCapabilities: [],
          },
        ],
      },
    });
    let host!: ReturnType<typeof createExtensionHost>;
    const disposeRoot = createRoot((dispose) => {
      host = createExtensionHost({
        enablement: { effectiveSet },
        entries: [
          {
            id: AGENT_GRAPH_ID,
            version: '1.2.0',
            load: async () => ({
              default: {
                handlers: { overviewPanel: () => <div /> },
              },
            }),
          },
        ],
        manifests: [manifest],
        platform: 'web',
        commands: HOTKEY_COMMAND_SINK,
        translate: (ns, key) => `${ns}.${key}`,
      });
      return dispose;
    });

    try {
      await waitFor(() =>
        expect(host.health(AGENT_GRAPH_ID)?.state).toBe('enabled')
      );

      render(() => (
        <ExtensionHostContextProvider host={host}>
          <ExtensionsSettingsTab />
        </ExtensionHostContextProvider>
      ));

      const openButton = await screen.findByRole('button', {
        name: 'Open Agent Graph',
      });
      fireEvent.click(openButton);

      expect(mocks.openWithSplit).toHaveBeenCalledWith(
        expect.objectContaining({
          type: 'component',
          id: 'extension-view',
          params: { extension: AGENT_GRAPH_ID, view: 'agent-graph-overview' },
        }),
        { activate: true, search: {} }
      );
      expect(mocks.closeSettings).toHaveBeenCalledTimes(1);
    } finally {
      await host.dispose();
      disposeRoot();
    }
  });
});
