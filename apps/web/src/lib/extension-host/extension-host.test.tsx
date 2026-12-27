/**
 * @vitest-environment jsdom
 */

import { setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createRoot, createSignal, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EffectiveSetState } from './context/contracts';
import { ExtensionHostContextProvider } from './context/extension-host-context';
import type {
  ExtensionEntry,
  ExtensionModule,
  HostManifest,
} from './core/types';
import {
  launchPackageFirstRun,
  openExtensionPanel,
  splitContentForRef,
} from './extension-host';
import { HOTKEY_COMMAND_SINK } from './hotkey-command-sink';
import { createExtensionHost, type ExtensionHost } from './primitives/host';
import {
  dropMarks,
  forgetCutLoads,
  readBoot,
  tabSafeMode,
  withLoadMarks,
} from './primitives/load-marks';
import { ExtensionViewPane } from './views/extension-view-pane';

const mocks = vi.hoisted(() => ({
  openWithSplit: vi.fn(),
  returnFocus: vi.fn(),
  setDisplayName: vi.fn(),
  activeContent: undefined as
    | { type: string; id: string; params?: Record<string, unknown> }
    | undefined,
}));

vi.mock('@app/signal/splitLayout', () => ({
  globalSplitManager: () => ({
    openWithSplit: mocks.openWithSplit,
    returnFocus: mocks.returnFocus,
    activeSplit: () => ({
      id: 'split-1',
      content: () => mocks.activeContent,
    }),
    splits: () => [],
  }),
}));

vi.mock('@components/app/split-layout/layoutUtils', () => ({
  useSplitPanel: () => ({
    handle: {
      id: 'split-1',
      setDisplayName: mocks.setDisplayName,
    },
  }),
}));

vi.mock('@app/lib/analytics/analytics-context', () => ({
  useAnalytics: () => ({ track: vi.fn() }),
}));
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: false }),
}));
vi.mock('@app/features/calendar/utils/preferences', () => ({
  useCalendarPreferences: () => [{ showNextMeetingBadge: false }],
}));
vi.mock('@app/features/channels-view/use-has-active-call', () => ({
  useHasActiveChannelsCall: () => () => false,
}));
vi.mock('@components/app/split-layout/layout', () => ({
  useSplitLayout: () => ({ openWithSplit: vi.fn(), preloadContent: vi.fn() }),
}));
vi.mock('@components/app/app-sidebar/sidebar', () => ({
  navigateToSidebarView: vi.fn(),
  sidebarContent: (id: string) => ({ type: 'component', id }),
  SidebarOpenInSplitMenu: (props: { children: JSX.Element }) => props.children,
}));
vi.mock('@components/app/use-navigation-unread', () => ({
  useNavigationUnread: () => ({ has: () => false, count: () => 0 }),
}));
vi.mock('@components/app/sidebar-next/create-button', () => ({
  SidebarRailCreateButton: () => null,
}));
vi.mock('@components/app/sidebar-next/search-bar-button', () => ({
  SearchRailButton: () => null,
}));
vi.mock('@components/app/sidebar-next/footer-actions', () => ({
  FooterActions: () => null,
}));
vi.mock('@components/app/sidebar-next/more-menu', () => ({
  MoreMenu: () => null,
}));
vi.mock('@components/app/sidebar-next/return-to-call-button', () => ({
  ReturnToCallButton: () => null,
}));
vi.mock('@components/app/sidebar-next/use-nav-item-gates', () => ({
  useNavItemGates: () => () => ({
    isEnabled: () => false,
    isHidden: () => false,
  }),
}));
vi.mock('@components/app/sidebar-next/use-sidebar-prefs', () => ({
  useSidebarPrefs: () => ({
    prefs: () => ({
      position: 'left',
      density: 'C',
      iconSet: 'phosphor',
      order: [],
      hidden: new Set(),
    }),
    setPosition: vi.fn(),
    setDensity: vi.fn(),
    setIconSet: vi.fn(),
    setOrder: vi.fn(),
    toggleHidden: vi.fn(),
    reset: vi.fn(),
  }),
}));
vi.mock('@components/app/sidebar-next/nav-items', () => ({
  visibleNavItems: () => [],
}));
vi.mock('@components/app/sidebar-next/queries/use-next-meeting-badge', () => ({
  useNextMeetingBadge: () => () => undefined,
}));

const PANEL_PKG_ID = 'rox.activity-board';
const CMD_PKG_ID = 'rox.ext.linear';
const SIDE_PANEL_PKG_ID = 'rox.agent-session-inspector';
const CMD_OVER_PANEL_PKG_ID = 'rox.office-readonly';
const SETTINGS_ONLY_ID = 'rox.git-worktrees';

const panelManifest: HostManifest = {
  manifestVersion: '0.1',
  id: PANEL_PKG_ID,
  publisher: { id: 'rox', name: 'Rox' },
  version: '0.1.1',
  display: { nameKey: 'card_name', summaryKey: 's', descriptionKey: 'd' },
  listing: {
    firstRun: { labelKey: 'listing_first_run', panel: 'activity-board' },
  },
  compatibility: {
    rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.2.0' },
  },
  platforms: ['web'],
  locales: { namespace: 'extActivityBoard', supported: ['en', 'ru'] },
  contributions: [
    {
      kind: 'panel',
      id: 'activity-board',
      titleKey: 'panel_board',
      placement: 'rail',
      icon: 'activity',
      handler: 'boardPanel',
    },
  ],
  permissions: [],
  license: 'MIT',
  source: { kind: 'original' },
};

const commandManifest: HostManifest = {
  manifestVersion: '0.1',
  id: CMD_PKG_ID,
  publisher: { id: 'rox', name: 'Rox' },
  version: '0.1.1',
  display: { nameKey: 'card_name', summaryKey: 's', descriptionKey: 'd' },
  listing: {
    firstRun: { labelKey: 'listing_first_run', command: 'open-issue' },
  },
  compatibility: {
    rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.2.0' },
  },
  platforms: ['web'],
  locales: { namespace: 'extLinear', supported: ['en', 'ru'] },
  contributions: [
    {
      kind: 'command',
      id: 'open-issue',
      titleKey: 'action_open_issue',
      handler: 'openIssueCommand',
    },
  ],
  permissions: [],
  license: 'MIT',
  source: { kind: 'original' },
};

const settingsOnlyManifest: HostManifest = {
  manifestVersion: '0.1',
  id: SETTINGS_ONLY_ID,
  publisher: { id: 'rox', name: 'Rox' },
  version: '0.1.1',
  display: { nameKey: 'card_name', summaryKey: 's', descriptionKey: 'd' },
  compatibility: {
    rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.2.0' },
  },
  platforms: ['web'],
  locales: { namespace: 'extGitWorktrees', supported: ['en', 'ru'] },
  contributions: [
    {
      kind: 'settingsPage',
      id: 'settings',
      titleKey: 'panel_settings',
      handler: 'settingsPage',
    },
  ],
  permissions: [],
  license: 'MIT',
  source: { kind: 'original' },
};

const sidePanelManifest: HostManifest = {
  manifestVersion: '0.1',
  id: SIDE_PANEL_PKG_ID,
  publisher: { id: 'rox', name: 'Rox' },
  version: '0.1.1',
  display: { nameKey: 'card_name', summaryKey: 's', descriptionKey: 'd' },
  listing: {
    firstRun: { labelKey: 'listing_first_run', panel: 'inspector' },
  },
  compatibility: {
    rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.2.0' },
  },
  platforms: ['web'],
  locales: { namespace: 'extInspector', supported: ['en', 'ru'] },
  contributions: [
    {
      kind: 'panel',
      id: 'inspector',
      titleKey: 'panel_inspector',
      placement: 'side-panel',
      handler: 'inspectorPanel',
    },
  ],
  permissions: [],
  license: 'MIT',
  source: { kind: 'original' },
};

const cmdOverPanelManifest: HostManifest = {
  manifestVersion: '0.1',
  id: CMD_OVER_PANEL_PKG_ID,
  publisher: { id: 'rox', name: 'Rox' },
  version: '0.1.1',
  display: { nameKey: 'card_name', summaryKey: 's', descriptionKey: 'd' },
  listing: {
    firstRun: { labelKey: 'listing_first_run', command: 'open-local-file' },
  },
  compatibility: {
    rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.2.0' },
  },
  platforms: ['web'],
  locales: { namespace: 'extOffice', supported: ['en', 'ru'] },
  contributions: [
    {
      kind: 'panel',
      id: 'office-viewer',
      titleKey: 'panel_viewer',
      placement: 'split',
      handler: 'viewerPanel',
    },
    {
      kind: 'command',
      id: 'open-local-file',
      titleKey: 'cmd_open',
      handler: 'openFileCommand',
    },
  ],
  permissions: [],
  license: 'MIT',
  source: { kind: 'original' },
};

const cleanups: Array<() => Promise<void> | void> = [];

function createTestExtensionHost(initial: EffectiveSetState) {
  const commandSpy = vi.fn();
  const [effectiveSet, setEffectiveSet] =
    createSignal<EffectiveSetState>(initial);
  const entries: ExtensionEntry[] = [
    {
      id: PANEL_PKG_ID,
      version: '0.1.1',
      load: async () => ({
        default: {
          handlers: {
            boardPanel: () => <div data-testid="board-panel">Board ready</div>,
          },
        } as ExtensionModule,
      }),
    },
    {
      id: CMD_PKG_ID,
      version: '0.1.1',
      load: async () => ({
        default: {
          handlers: {
            openIssueCommand: commandSpy,
          },
        } as ExtensionModule,
      }),
    },
    {
      id: SETTINGS_ONLY_ID,
      version: '0.1.1',
      load: async () => ({
        default: {
          handlers: {
            settingsPage: () => <div />,
          },
        } as ExtensionModule,
      }),
    },
    {
      id: SIDE_PANEL_PKG_ID,
      version: '0.1.1',
      load: async () => ({
        default: {
          handlers: {
            inspectorPanel: () => (
              <div data-testid="inspector-panel">Inspector ready</div>
            ),
          },
        } as ExtensionModule,
      }),
    },
    {
      id: CMD_OVER_PANEL_PKG_ID,
      version: '0.1.1',
      load: async () => ({
        default: {
          handlers: {
            viewerPanel: () => <div />,
            openFileCommand: commandSpy,
          },
        } as ExtensionModule,
      }),
    },
  ];
  let host!: ExtensionHost;
  const disposeRoot = createRoot((dispose) => {
    host = createExtensionHost({
      enablement: { effectiveSet },
      entries,
      manifests: [
        panelManifest,
        commandManifest,
        settingsOnlyManifest,
        sidePanelManifest,
        cmdOverPanelManifest,
      ],
      platform: 'web',
      commands: HOTKEY_COMMAND_SINK,
      translate: (ns, key) => `${ns}.${key}`,
    });
    return dispose;
  });
  cleanups.push(async () => {
    await host.dispose();
    disposeRoot();
  });
  return { host, setEffectiveSet, commandSpy };
}

beforeEach(() => {
  setInterfaceLanguage('ru');
  mocks.openWithSplit.mockClear();
  mocks.returnFocus.mockClear();
  mocks.setDisplayName.mockClear();
  mocks.activeContent = undefined;
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    }
  );
});

afterEach(async () => {
  cleanup();
  vi.unstubAllGlobals();
  for (const fn of cleanups.splice(0)) await fn();
});

describe('launchPackageFirstRun & openExtensionPanel', () => {
  it('opens the firstRun panel, runs command-only extensions, and returns false for settings-only packages', async () => {
    const { host, commandSpy } = createTestExtensionHost({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p1' },
        packages: [
          {
            id: PANEL_PKG_ID,
            version: '0.1.1',
            installId: 'i1',
            grantedCapabilities: [],
          },
          {
            id: CMD_PKG_ID,
            version: '0.1.1',
            installId: 'i2',
            grantedCapabilities: [],
          },
          {
            id: SETTINGS_ONLY_ID,
            version: '0.1.1',
            installId: 'i3',
            grantedCapabilities: [],
          },
        ],
      },
    });

    await vi.waitFor(() =>
      expect(host.health(PANEL_PKG_ID)?.state).toBe('enabled')
    );

    const onOpenPanel = vi.fn();
    expect(launchPackageFirstRun(host, PANEL_PKG_ID, { onOpenPanel })).toBe(
      true
    );
    expect(onOpenPanel).toHaveBeenCalledTimes(1);
    expect(mocks.openWithSplit).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'component',
        id: 'extension-view',
        params: { extension: PANEL_PKG_ID, view: 'activity-board' },
      }),
      { activate: true, search: {} }
    );

    const cmdOpenPanel = vi.fn();
    expect(
      launchPackageFirstRun(host, CMD_PKG_ID, { onOpenPanel: cmdOpenPanel })
    ).toBe(true);
    expect(cmdOpenPanel).not.toHaveBeenCalled();
    await vi.waitFor(() => expect(commandSpy).toHaveBeenCalledTimes(1));

    expect(launchPackageFirstRun(host, SETTINGS_ONLY_ID)).toBe(false);
    expect(launchPackageFirstRun(undefined, PANEL_PKG_ID)).toBe(false);
  });

  it('openExtensionPanel works directly', () => {
    openExtensionPanel(PANEL_PKG_ID, 'activity-board');
    expect(mocks.openWithSplit).toHaveBeenCalledTimes(1);
  });

  it('opens side-panel firstRun panels and honors explicit firstRun commands before panels', async () => {
    const { host, commandSpy } = createTestExtensionHost({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p1' },
        packages: [
          {
            id: SIDE_PANEL_PKG_ID,
            version: '0.1.1',
            installId: 'i4',
            grantedCapabilities: [],
          },
          {
            id: CMD_OVER_PANEL_PKG_ID,
            version: '0.1.1',
            installId: 'i5',
            grantedCapabilities: [],
          },
        ],
      },
    });

    await vi.waitFor(() => {
      expect(host.health(SIDE_PANEL_PKG_ID)?.state).toBe('enabled');
      expect(host.health(CMD_OVER_PANEL_PKG_ID)?.state).toBe('enabled');
    });

    const onOpenPanel = vi.fn();
    expect(
      launchPackageFirstRun(host, SIDE_PANEL_PKG_ID, { onOpenPanel })
    ).toBe(true);
    expect(onOpenPanel).toHaveBeenCalledTimes(1);
    expect(mocks.openWithSplit).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'component',
        id: 'extension-view',
        params: { extension: SIDE_PANEL_PKG_ID, view: 'inspector' },
      }),
      { activate: true, search: {} }
    );

    mocks.openWithSplit.mockClear();
    expect(launchPackageFirstRun(host, CMD_OVER_PANEL_PKG_ID)).toBe(true);
    expect(mocks.openWithSplit).not.toHaveBeenCalled();
    await vi.waitFor(() => expect(commandSpy).toHaveBeenCalledTimes(1));
  });
});

describe('splitContentForRef', () => {
  const provides = (fileType: string) => fileType === 'od-design';
  const ref = (type: 'document' | 'file', id: string) => ({
    type,
    id,
    title: id,
  });
  const fileTypes: Record<string, string> = {
    deck: 'od-design',
    note: 'md',
  };
  const fileTypeOf = async (id: string) => fileTypes[id];

  it('opens document and file refs of a provider format in the document host', async () => {
    for (const type of ['document', 'file'] as const) {
      expect(
        await splitContentForRef(ref(type, 'deck'), provides, fileTypeOf)
      ).toEqual({ type: 'unknown', id: 'deck' });
    }
  });

  it('keeps the built-in block for formats no provider declares', async () => {
    expect(
      await splitContentForRef(ref('document', 'note'), provides, fileTypeOf)
    ).toEqual({ type: 'md', id: 'note' });
    expect(
      await splitContentForRef(ref('document', 'gone'), provides, fileTypeOf)
    ).toEqual({ type: 'md', id: 'gone' });
    expect(
      await splitContentForRef(ref('file', 'note'), provides, fileTypeOf)
    ).toEqual({ type: 'unknown', id: 'note' });
  });

  it('does not look up the file type when no provider is registered', async () => {
    const lookup = vi.fn(fileTypeOf);
    expect(
      await splitContentForRef(ref('document', 'deck'), undefined, lookup)
    ).toEqual({ type: 'md', id: 'deck' });
    expect(lookup).not.toHaveBeenCalled();
  });
});

describe('ExtensionViewPane', () => {
  it('shows loading while enablement is pending, then mounts and sets split displayName when ready', async () => {
    const { host, setEffectiveSet } = createTestExtensionHost({
      status: 'pending',
    });

    render(() => (
      <ExtensionHostContextProvider host={host}>
        <ExtensionViewPane
          params={{ extension: PANEL_PKG_ID, view: 'activity-board' }}
        />
      </ExtensionHostContextProvider>
    ));

    expect(document.querySelector('[data-extension-loading]')).toBeTruthy();
    expect(document.querySelector('[data-extension-off]')).toBeNull();

    setEffectiveSet({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p1' },
        packages: [
          {
            id: PANEL_PKG_ID,
            version: '0.1.1',
            installId: 'i1',
            grantedCapabilities: [],
          },
        ],
      },
    });

    expect(await screen.findByTestId('board-panel')).toBeTruthy();
    expect(mocks.setDisplayName).toHaveBeenCalledWith(
      'extActivityBoard.panel_board'
    );

    setEffectiveSet({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p1' },
        packages: [],
      },
    });

    await vi.waitFor(() =>
      expect(document.querySelector('[data-extension-off]')).toBeTruthy()
    );
  });

  it('renders enabled side-panel panels opened via ExtensionViewPane', async () => {
    const { host } = createTestExtensionHost({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p1' },
        packages: [
          {
            id: SIDE_PANEL_PKG_ID,
            version: '0.1.1',
            installId: 'i4',
            grantedCapabilities: [],
          },
        ],
      },
    });

    render(() => (
      <ExtensionHostContextProvider host={host}>
        <ExtensionViewPane
          params={{ extension: SIDE_PANEL_PKG_ID, view: 'inspector' }}
        />
      </ExtensionHostContextProvider>
    ));

    expect(await screen.findByTestId('inspector-panel')).toBeTruthy();
    expect(document.querySelector('[data-extension-off]')).toBeNull();
  });
});

describe('SidebarRail extension panels', () => {
  it('renders enabled rail panels as 40px buttons and opens them on click', async () => {
    const { SidebarRail } = await import(
      '@components/app/sidebar-next/sidebar-rail'
    );
    const { host } = createTestExtensionHost({
      status: 'ready',
      set: {
        identity: { userId: 'u1', teamId: undefined, profileId: 'p1' },
        packages: [
          {
            id: PANEL_PKG_ID,
            version: '0.1.1',
            installId: 'i1',
            grantedCapabilities: [],
          },
        ],
      },
    });

    await vi.waitFor(() =>
      expect(host.health(PANEL_PKG_ID)?.state).toBe('enabled')
    );

    render(() => (
      <ExtensionHostContextProvider host={host}>
        <SidebarRail />
      </ExtensionHostContextProvider>
    ));

    const button = await screen.findByRole('button', {
      name: 'Доска активности',
    });
    expect(button.getAttribute('data-sidebar-extension-item')).toBe(
      `${PANEL_PKG_ID}/activity-board`
    );

    fireEvent.click(button);
    expect(mocks.openWithSplit).toHaveBeenCalledWith(
      expect.objectContaining({
        type: 'component',
        id: 'extension-view',
        params: { extension: PANEL_PKG_ID, view: 'activity-board' },
      }),
      { activate: true, search: {} }
    );
  });
});

describe('safe mode load marks', () => {
  function memoryStore() {
    const values = new Map<string, string>();
    return {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => {
        values.set(key, value);
      },
      removeItem: (key: string) => {
        values.delete(key);
      },
    };
  }

  const loader = (outcome: 'ok' | 'fail' | 'hang'): ExtensionEntry => ({
    id: 'p.a',
    version: '1.0.0',
    load: () =>
      outcome === 'hang'
        ? new Promise(() => {})
        : outcome === 'fail'
          ? Promise.reject(new Error('chunk failed'))
          : Promise.resolve({ default: {} as ExtensionModule }),
  });

  it('turns safe mode on after 3 starts cut while a chunk loaded and names the package', () => {
    const store = memoryStore();
    for (const start of [1, 2, 3]) {
      const boot = readBoot(store);
      expect(boot.crashLoop).toBe(false);
      expect(boot.cutLoads).toBe(start - 1);
      // The start dies while the chunk of p.a loads.
      withLoadMarks([loader('hang')], store)[0]
        ?.load()
        .catch(() => undefined);
    }
    const fourth = readBoot(store);
    expect(fourth).toEqual({ cutLoads: 3, suspects: ['p.a'], crashLoop: true });
    forgetCutLoads(store);
    expect(readBoot(store).crashLoop).toBe(false);
  });

  it('does not count starts cut before any chunk, a closed tab or a failed import', async () => {
    const store = memoryStore();
    for (const _ of [1, 2, 3, 4]) readBoot(store);
    expect(readBoot(store).cutLoads).toBe(0);

    withLoadMarks([loader('hang')], store)[0]
      ?.load()
      .catch(() => undefined);
    dropMarks(store);
    expect(readBoot(store).cutLoads).toBe(0);

    await expect(
      withLoadMarks([loader('fail')], store)[0]?.load()
    ).rejects.toThrow('chunk failed');
    expect(readBoot(store).cutLoads).toBe(0);
  });

  it('a clean chunk load clears the count', async () => {
    const store = memoryStore();
    withLoadMarks([loader('hang')], store)[0]
      ?.load()
      .catch(() => undefined);
    expect(readBoot(store).cutLoads).toBe(1);
    await withLoadMarks([loader('ok')], store, (run) => run())[0]?.load();
    expect(readBoot(store).cutLoads).toBe(0);
  });

  it('reads ?safe=1 as tab-only safe mode', () => {
    expect(tabSafeMode('?safe=1')).toBe(true);
    expect(tabSafeMode('?safe=0&x=1')).toBe(false);
    expect(tabSafeMode('')).toBe(false);
  });
});
