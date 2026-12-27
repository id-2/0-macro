/**
 * @vitest-environment jsdom
 */

import previousThemeCheckManifest from '@app/extensions/rox.theme-check/previous/rox-extension.json';
import { useChoiceAnswer } from '@app/features/dynamic-ui/choice-answer';
import { getActiveCommandsFromScope } from '@core/hotkey/getCommands';
import { setActiveScope } from '@core/hotkey/state';
import {
  defineExtension,
  type ExtensionManifest,
  type ServerHandlersOf,
  type WebHandlersOf,
} from '@rox-one/extension-sdk';
import { createTestHost, fixtureRef } from '@rox-one/extension-sdk/testing';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from '@solidjs/testing-library';
import { createRoot, createSignal, For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ExtensionHostContextProvider } from '../context/extension-host-context';
import { agentToolName } from '../core/rules';
import {
  CONTRIBUTION_KINDS,
  EVENT_NAME_PATTERN,
  type ExtensionEntry,
  HOST_EVENT_TOPICS,
  type HostManifest,
} from '../core/types';
import { CARD_ANSWER_NAMESPACE, uuidV5 } from '../core/uuid-v5';
import { HOTKEY_COMMAND_SINK } from '../hotkey-command-sink';
import { bindBuiltInWorkerEntry } from '../sandbox/built-in-worker';
import {
  CONTROL_ENABLED,
  CONTROL_ID,
  CONTROL_MANIFEST,
  type ControlSpies,
  controlEntries,
  controlModule,
  createControlSpies,
  createFakeEnablement,
  createFakeNotifications,
  createFakeSessionUpdates,
  profileSet,
  THROWING_ENABLED,
  THROWING_ID,
  THROWING_MANIFEST,
} from '../tests/control-package';
import { DocumentProviderHost } from '../views/document-provider';
import { ExtensionChatCard } from '../views/extension-chat-card';
import { RenderedContribution } from '../views/rendered-contribution';
import { TaskRunStatus } from '../views/task-run-status';
import type { BrokerRequest, BrokerResponse, BrokerTransport } from './broker';
import { createExtensionHost, type ExtensionHost } from './host';
import { holderKeyFor } from './slots';
import type { StyleTargetSurface } from './style-slots';
import {
  applyTransforms,
  type TransformOutput,
  type TransformRow,
} from './transforms';

vi.mock('@core/mobile/isTouchDevice', () => ({ isTouchDevice: () => false }));
vi.mock('@app/lib/i18n', () => ({ t: (key: string) => key }));
vi.mock('@app/features/dynamic-ui/render', () => ({
  Compose: (props: { view: { widgets?: { kind?: string }[] } }) => {
    const answer = useChoiceAnswer();
    return (
      <div data-testid="dynamic-ui-compose">
        <span>widgets:{props.view.widgets?.length ?? 0}</span>
        {answer ? (
          <button
            type="button"
            data-testid="mock-choice-send"
            onClick={() => answer.send({ choiceId: 'plan', values: ['b'] })}
          >
            {answer.state()}
          </button>
        ) : (
          <span data-testid="mock-choice-readonly">readonly</span>
        )}
      </div>
    );
  },
}));
vi.mock('@app/features/dynamic-ui/widgets/Md', () => ({
  Md: (props: { markdown: string }) => (
    <div data-testid="dynamic-ui-md">{props.markdown}</div>
  ),
}));
vi.mock('@ui', () => {
  const Card = (props: { children?: JSX.Element }) => props.children;
  Card.Body = (props: { children?: JSX.Element }) => props.children;
  return { Card };
});

const CONTROL_TITLE = 'extTestControl.commandTitle';

type Harness = {
  host: ExtensionHost;
  spies: ControlSpies;
  loadControl: ReturnType<typeof controlEntries>['loadControl'];
  enablement: ReturnType<typeof createFakeEnablement>;
  notifications: ReturnType<typeof createFakeNotifications>;
  sessionUpdates: ReturnType<typeof createFakeSessionUpdates>;
  errors: ReturnType<typeof vi.fn>;
  requests: BrokerRequest[];
  openBeside: ReturnType<typeof vi.fn>;
  setProtectedSurface: (value: boolean) => void;
  setTransportHandler: (
    fn: (req: BrokerRequest) => BrokerResponse | Promise<BrokerResponse>
  ) => void;
  dispose: () => void;
};

const harnesses: Harness[] = [];

function createHarness(
  initial = profileSet('profile-a', [CONTROL_ENABLED]),
  extra?: {
    manifests?: HostManifest[];
    entries?: ExtensionEntry[];
    openPanel?: (packageId: string, contributionId: string) => void;
    surfacesEnabled?: () => boolean;
    styleSurface?: StyleTargetSurface;
  }
): Harness {
  const spies = createControlSpies();
  const { entries, loadControl } = controlEntries(spies);
  const enablement = createFakeEnablement(initial);
  const notifications = createFakeNotifications();
  const sessionUpdates = createFakeSessionUpdates();
  const errors = vi.fn();
  const requests: BrokerRequest[] = [];
  const openBeside = vi.fn();
  let protectedSurface = false;
  let transportHandler: (
    req: BrokerRequest
  ) => BrokerResponse | Promise<BrokerResponse> = () => ({
    status: 200,
    body: { value: {} },
  });
  const transport: BrokerTransport = {
    send: async (req) => {
      requests.push(req);
      return transportHandler(req);
    },
  };
  return createRoot((dispose) => {
    const host = createExtensionHost({
      enablement: enablement.source,
      entries: [...entries, ...(extra?.entries ?? [])],
      manifests: [
        CONTROL_MANIFEST,
        THROWING_MANIFEST,
        ...(extra?.manifests ?? []),
      ],
      platform: 'web',
      commands: HOTKEY_COMMAND_SINK,
      translate: (namespace, key) => `${namespace}.${key}`,
      notifications: notifications.feed,
      sessionUpdates: sessionUpdates.feed,
      transport,
      openPanel: extra?.openPanel,
      openBeside,
      protectedSurface: () => protectedSurface,
      reportError: errors,
      surfacesEnabled: extra?.surfacesEnabled,
      styleSurface: extra?.styleSurface,
    });
    const harness: Harness = {
      host,
      spies,
      loadControl,
      enablement,
      notifications,
      sessionUpdates,
      errors,
      requests,
      openBeside,
      setProtectedSurface: (v) => {
        protectedSurface = v;
      },
      setTransportHandler: (fn) => {
        transportHandler = fn;
      },
      dispose,
    };
    harnesses.push(harness);
    return harness;
  });
}

function paletteTitles(): string[] {
  return getActiveCommandsFromScope('global').map((command) =>
    typeof command.description === 'function'
      ? command.description()
      : command.description
  );
}

function registrationsOf(host: ExtensionHost, id: string) {
  return host.health(id)?.registrations;
}

async function settled(host: ExtensionHost, id: string, state: string) {
  await vi.waitFor(() => expect(host.health(id)?.state).toBe(state));
}

beforeEach(() => setActiveScope('global'));

afterEach(async () => {
  cleanup();
  for (const harness of harnesses.splice(0)) {
    await harness.host.dispose();
    harness.dispose();
  }
});

describe('test.control registers in every contribution kind', () => {
  it('shows manifest rows while the chunk stays cold', async () => {
    const { host, loadControl } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');

    const counts = registrationsOf(host, CONTROL_ID);
    for (const kind of CONTRIBUTION_KINDS) expect(counts?.[kind], kind).toBe(1);
    expect(host.stats().loadedChunks).toEqual([]);
    expect(loadControl).not.toHaveBeenCalled();
    expect(paletteTitles()).toContain(CONTROL_TITLE);
    expect(host.sidePanelsFor('document')).toHaveLength(1);
    expect(
      host.objectActionsFor([{ type: 'task', id: 't1', title: 'T1' }])
    ).toHaveLength(1);
    expect(
      host.objectActionsFor([{ type: 'channel', id: 'c1', title: 'C1' }])
    ).toHaveLength(0);
    expect(host.chatCardFor('ext__test_control__control_tool')?.key).toBe(
      'test.control/control-card'
    );
  });

  it('loads the module once on the first activation event and runs handlers', async () => {
    const { host, spies, loadControl, notifications } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');

    await host.runCommand('test.control/control-command');
    await host.runCommand('test.control/control-command');
    await host.runObjectAction('test.control/control-action', [
      { type: 'document', id: 'd1', title: 'D1' },
    ]);
    notifications.push('n1');

    await vi.waitFor(() => expect(spies.notification).toHaveBeenCalledTimes(1));
    expect(loadControl).toHaveBeenCalledTimes(1);
    expect(spies.activate).toHaveBeenCalledTimes(1);
    expect(spies.command).toHaveBeenCalledTimes(2);
    expect(spies.action).toHaveBeenCalledWith(expect.anything(), [
      { type: 'document', id: 'd1', title: 'D1' },
    ]);
    expect(host.health(CONTROL_ID)).toMatchObject({
      state: 'active',
      chunkLoaded: true,
    });
    expect(host.stats().loadedChunks).toEqual([CONTROL_ID]);
  });

  it('renders a side panel contribution through its boundary', async () => {
    const { host } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    render(() => (
      <RenderedContribution
        host={host}
        contributionKey="test.control/control-panel"
        props={{ target: { type: 'document', id: 'd1', title: 'D1' } }}
      />
    ));
    expect(await screen.findByTestId('control-panel')).toBeTruthy();
  });
});

it('keeps the previous bundled Theme Check command native', async () => {
  const { id, version } = previousThemeCheckManifest;
  const openPanel = vi.fn();
  const { host } = createHarness(
    profileSet('profile-a', [
      {
        id,
        version,
        installId: 'theme-check-rollback',
        grantedCapabilities: [],
      },
    ]),
    {
      manifests: [previousThemeCheckManifest as unknown as HostManifest],
      entries: [
        bindBuiltInWorkerEntry({
          id,
          version,
          load: () => import('@app/extensions/rox.theme-check/previous'),
        }),
      ],
      openPanel,
    }
  );

  await settled(host, id, 'enabled');
  await host.runCommand(`${id}/open-theme-check`);
  expect(openPanel).toHaveBeenCalledExactlyOnceWith(id, 'theme-check');
});

describe('disable removes every contribution and listener', () => {
  it('leaves zero registrations, zero listeners and no palette row', async () => {
    const { host, spies, enablement, notifications } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    await host.runCommand('test.control/control-command');
    expect(notifications.count()).toBe(1);
    expect(host.busListeners()).toBe(2);

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');

    const counts = registrationsOf(host, CONTROL_ID);
    for (const kind of CONTRIBUTION_KINDS) expect(counts?.[kind], kind).toBe(0);
    expect(counts?.disposers).toBe(0);
    expect(host.stats().liveRegistrations).toBe(0);
    expect(host.busListeners()).toBe(0);
    expect(notifications.count()).toBe(0);
    expect(paletteTitles()).not.toContain(CONTROL_TITLE);
    expect(spies.deactivate).toHaveBeenCalledTimes(1);
    expect(host.sidePanelsFor('document')).toEqual([]);
    expect(host.chatCardFor('ext__test_control__control_tool')).toBeUndefined();

    host.emit('notification.received', { notificationId: 'n2' });
    notifications.push('n3');
    await Promise.resolve();
    expect(spies.notification).not.toHaveBeenCalled();
    // The chunk stays in memory until reload, and health says so.
    expect(host.health(CONTROL_ID)?.chunkLoaded).toBe(true);
  });

  it('a rendered contribution of a disabled package shows the off state', async () => {
    const { host, enablement } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    render(() => (
      <RenderedContribution
        host={host}
        contributionKey="test.control/control-panel"
        props={{}}
      />
    ));
    expect(await screen.findByText('extensionHost.off')).toBeTruthy();
    expect(screen.queryByTestId('control-panel')).toBeNull();
  });

  it('a mounted pane switches to the off state when the package is disabled', async () => {
    const { host, enablement, spies } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    render(() => (
      <RenderedContribution
        host={host}
        contributionKey="test.control/control-panel"
        props={{ target: { type: 'document', id: 'd1', title: 'D1' } }}
      />
    ));
    expect(await screen.findByTestId('control-panel')).toBeTruthy();

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');

    expect(await screen.findByText('extensionHost.off')).toBeTruthy();
    expect(screen.queryByTestId('control-panel')).toBeNull();
    expect(spies.renderPanel).toHaveBeenCalledTimes(1);
  });

  it('a revoked capability deactivates the package', async () => {
    const { host, enablement } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    enablement.setEffectiveSet(
      profileSet('profile-a', [{ ...CONTROL_ENABLED, grantedCapabilities: [] }])
    );
    await settled(host, CONTROL_ID, 'disabled');
    expect(host.health(CONTROL_ID)?.lastErrorCode).toBe('PERMISSION_DENIED');
    expect(host.stats().liveRegistrations).toBe(0);
  });
});

describe('loading and unloading while the app runs', () => {
  const NEIGHBOUR_ID = 'test.neighbour';
  const neighbourEnabled = {
    ...CONTROL_ENABLED,
    id: NEIGHBOUR_ID,
    installId: 'install-neighbour',
  };

  function createPair() {
    const neighbour = createControlSpies();
    const harness = createHarness(profileSet('profile-a', [neighbourEnabled]), {
      manifests: [
        {
          ...CONTROL_MANIFEST,
          id: NEIGHBOUR_ID,
          locales: { namespace: 'extTestNeighbour', supported: ['en'] },
        },
      ],
      entries: [
        {
          id: NEIGHBOUR_ID,
          version: '1.0.0',
          load: async () => ({ default: controlModule(neighbour) }),
        },
      ],
    });
    render(() => (
      <For each={[NEIGHBOUR_ID, CONTROL_ID]}>
        {(id) => (
          <section data-testid={id}>
            <RenderedContribution
              host={harness.host}
              contributionKey={`${id}/control-panel`}
              props={{ target: { type: 'document', id: 'd1', title: 'D1' } }}
            />
          </section>
        )}
      </For>
    ));
    const pane = (id: string) => within(screen.getByTestId(id));
    return { ...harness, neighbour, pane };
  }

  it('repeats on a mounted pane, leaves nothing behind and never touches a running neighbour', async () => {
    const { host, spies, enablement, notifications, errors, neighbour, pane } =
      createPair();
    await pane(NEIGHBOUR_ID).findByTestId('control-panel');
    const alone = host.stats().liveRegistrations;
    const listenersAlone = host.busListeners();

    for (let round = 1; round <= 10; round += 1) {
      enablement.setEffectiveSet(
        profileSet('profile-a', [neighbourEnabled, CONTROL_ENABLED])
      );
      await pane(CONTROL_ID).findByTestId('control-panel');
      await host.runCommand('test.control/control-command');
      expect(spies.command).toHaveBeenCalledTimes(round);

      enablement.setEffectiveSet(profileSet('profile-a', [neighbourEnabled]));
      await settled(host, CONTROL_ID, 'disabled');
      await pane(CONTROL_ID).findByText('extensionHost.off');
      expect(host.stats().liveRegistrations).toBe(alone);
      expect(host.busListeners()).toBe(listenersAlone);
      expect(notifications.count()).toBe(1);
    }

    expect(spies.deactivate).toHaveBeenCalledTimes(10);
    expect(pane(NEIGHBOUR_ID).getByTestId('control-panel')).toBeTruthy();
    expect(neighbour.renderPanel).toHaveBeenCalledTimes(1);
    expect(neighbour.deactivate).not.toHaveBeenCalled();
    expect(errors).not.toHaveBeenCalled();
  });

  it('settles on the last choice when the switch flips faster than a load', async () => {
    const { host, enablement, errors, pane } = createPair();
    await pane(NEIGHBOUR_ID).findByTestId('control-panel');
    for (let flip = 0; flip < 9; flip += 1) {
      enablement.setEffectiveSet(
        profileSet(
          'profile-a',
          flip % 2 === 0
            ? [neighbourEnabled, CONTROL_ENABLED]
            : [neighbourEnabled]
        )
      );
    }
    expect(await pane(CONTROL_ID).findByTestId('control-panel')).toBeTruthy();
    expect(host.health(CONTROL_ID)?.state).toBe('active');
    expect(host.health(NEIGHBOUR_ID)?.state).toBe('active');
    expect(errors).not.toHaveBeenCalled();
  });
});

describe('a throwing package is isolated', () => {
  it('fails alone while test.control activates and runs', async () => {
    const { host, spies, errors } = createHarness(
      profileSet('profile-a', [THROWING_ENABLED, CONTROL_ENABLED])
    );
    await settled(host, THROWING_ID, 'enabled');
    await settled(host, CONTROL_ID, 'enabled');

    await expect(
      host.runCommand('test.throwing/throwing-command')
    ).resolves.toBeUndefined();
    await host.runCommand('test.control/control-command');

    expect(host.health(THROWING_ID)).toMatchObject({
      state: 'failed',
      lastErrorCode: 'ACTIVATE_THREW',
      errorCount: 1,
    });
    expect(host.health(CONTROL_ID)?.state).toBe('active');
    expect(spies.command).toHaveBeenCalledTimes(1);
    expect(errors).toHaveBeenCalledWith(
      expect.any(Error),
      expect.objectContaining({
        code: 'ACTIVATE_THREW',
        extensionId: THROWING_ID,
      })
    );
  });

  it('a handler that keeps throwing suspends its package and nothing else', async () => {
    const { host, spies } = createHarness();
    spies.command.mockImplementation(() => {
      throw new Error('handler failed on purpose');
    });
    await settled(host, CONTROL_ID, 'enabled');
    for (let i = 0; i < 5; i++) {
      await host.runCommand('test.control/control-command');
    }
    await settled(host, CONTROL_ID, 'suspended');
    expect(host.health(CONTROL_ID)?.lastErrorCode).toBe('HANDLER_THREW');
    expect(host.stats().liveRegistrations).toBe(0);
    expect(paletteTitles()).not.toContain(CONTROL_TITLE);
  });

  it('recovers a suspended package at runtime when disabled and re-enabled in effectiveSet without reload', async () => {
    const { host, spies, enablement } = createHarness();
    let shouldThrow = true;
    spies.command.mockImplementation(() => {
      if (shouldThrow) throw new Error('transient crash budget failure');
    });
    await settled(host, CONTROL_ID, 'enabled');
    for (let i = 0; i < 5; i++) {
      await host.runCommand('test.control/control-command');
    }
    await settled(host, CONTROL_ID, 'suspended');
    expect(host.health(CONTROL_ID)?.errorCount).toBe(5);

    // An unchanged effective-set refresh keeps the suspension lock in place.
    enablement.setEffectiveSet(profileSet('profile-a', [CONTROL_ENABLED]));
    await Promise.resolve();
    expect(host.health(CONTROL_ID)?.state).toBe('suspended');

    // Disabling the package clears the suspension lock and resets error state.
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(host.health(CONTROL_ID)).toMatchObject({
      state: 'disabled',
      errorCount: 0,
    });
    expect(host.health(CONTROL_ID)?.lastErrorCode).toBeUndefined();

    // Re-enabling activates and runs handlers cleanly at runtime without page reload.
    shouldThrow = false;
    spies.command.mockClear();
    enablement.setEffectiveSet(profileSet('profile-a', [CONTROL_ENABLED]));
    await settled(host, CONTROL_ID, 'enabled');
    expect(paletteTitles()).toContain(CONTROL_TITLE);

    await host.runCommand('test.control/control-command');
    await settled(host, CONTROL_ID, 'active');
    expect(spies.command).toHaveBeenCalledTimes(1);
    expect(host.health(CONTROL_ID)?.errorCount).toBe(0);
  });

  it('recovers a suspended package in place via host.resume(id)', async () => {
    const { host, spies } = createHarness();
    let shouldThrow = true;
    spies.command.mockImplementation(() => {
      if (shouldThrow) throw new Error('transient crash budget failure');
    });
    await settled(host, CONTROL_ID, 'enabled');
    for (let i = 0; i < 5; i++) {
      await host.runCommand('test.control/control-command');
    }
    await settled(host, CONTROL_ID, 'suspended');

    shouldThrow = false;
    spies.command.mockClear();
    host.resume(CONTROL_ID);
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.health(CONTROL_ID)).toMatchObject({
      state: 'enabled',
      errorCount: 0,
    });
    expect(host.health(CONTROL_ID)?.lastErrorCode).toBeUndefined();
    expect(paletteTitles()).toContain(CONTROL_TITLE);

    await host.runCommand('test.control/control-command');
    await settled(host, CONTROL_ID, 'active');
    expect(spies.command).toHaveBeenCalledTimes(1);
  });

  it('filters contributions by contribution.platforms and enabledParts and updates dynamically on effectiveSet change', async () => {
    const PARTS_PKG_ID = 'test.parts';
    const baseCmd = vi.fn();
    const reportsCmd = vi.fn();
    const loadParts = vi.fn(async () => ({
      default: {
        handlers: {
          baseCmd,
          reportsCmd,
          boardPanel: () => <div data-testid="board-part-panel">board</div>,
        },
      },
    }));
    const partsManifest: HostManifest = {
      ...CONTROL_MANIFEST,
      id: PARTS_PKG_ID,
      locales: { namespace: 'extTestParts', supported: ['en', 'ru'] },
      permissions: [],
      parts: [
        { id: 'board', titleKey: 'partBoard', enabledByDefault: true },
        { id: 'reports', titleKey: 'partReports', enabledByDefault: false },
      ],
      contributions: [
        {
          kind: 'command',
          id: 'base-cmd',
          titleKey: 'baseCmdTitle',
          handler: 'baseCmd',
        },
        {
          kind: 'command',
          id: 'desktop-only-cmd',
          platforms: ['desktop'],
          titleKey: 'desktopCmdTitle',
          handler: 'desktopOnlyMissingOnWeb',
        },
        {
          kind: 'panel',
          id: 'board-panel',
          part: 'board',
          platforms: ['web'],
          titleKey: 'boardPanelTitle',
          placement: 'side-panel',
          objectTypes: ['document'],
          handler: 'boardPanel',
        },
        {
          kind: 'command',
          id: 'reports-cmd',
          part: 'reports',
          titleKey: 'reportsCmdTitle',
          handler: 'reportsCmd',
        },
      ],
    };

    const { host, enablement } = createHarness(
      profileSet('profile-a', [
        {
          id: PARTS_PKG_ID,
          version: '1.0.0',
          installId: 'install-parts',
          grantedCapabilities: [],
          enabledParts: ['board'],
        },
      ]),
      {
        manifests: [partsManifest],
        entries: [{ id: PARTS_PKG_ID, version: '1.0.0', load: loadParts }],
      }
    );

    await settled(host, PARTS_PKG_ID, 'enabled');
    expect(registrationsOf(host, PARTS_PKG_ID)).toMatchObject({
      command: 1,
      panel: 1,
    });
    expect(paletteTitles()).toContain('extTestParts.baseCmdTitle');
    expect(paletteTitles()).not.toContain('extTestParts.desktopCmdTitle');
    expect(paletteTitles()).not.toContain('extTestParts.reportsCmdTitle');
    expect(host.sidePanelsFor('document').map((r) => r.key)).toEqual([
      'test.parts/board-panel',
    ]);

    // Invoking excluded platform or part contributions is a safe no-op and keeps chunk cold.
    await host.runCommand('test.parts/desktop-only-cmd');
    await host.runCommand('test.parts/reports-cmd');
    expect(loadParts).not.toHaveBeenCalled();
    expect(host.health(PARTS_PKG_ID)?.errorCount).toBe(0);

    // Enabling the `reports` part dynamically registers `reports-cmd` while keeping `desktop-only-cmd` excluded.
    enablement.setEffectiveSet(
      profileSet('profile-a', [
        {
          id: PARTS_PKG_ID,
          version: '1.0.0',
          installId: 'install-parts',
          grantedCapabilities: [],
          enabledParts: ['board', 'reports'],
        },
      ])
    );
    await vi.waitFor(() =>
      expect(registrationsOf(host, PARTS_PKG_ID)?.command).toBe(2)
    );
    expect(paletteTitles()).toContain('extTestParts.reportsCmdTitle');
    expect(paletteTitles()).not.toContain('extTestParts.desktopCmdTitle');

    await host.runCommand('test.parts/reports-cmd');
    expect(reportsCmd).toHaveBeenCalledTimes(1);
    expect(host.health(PARTS_PKG_ID)?.state).toBe('active');

    // Disabling optional parts (`enabledParts: []`) removes part contributions and keeps part-less ones.
    enablement.setEffectiveSet(
      profileSet('profile-a', [
        {
          id: PARTS_PKG_ID,
          version: '1.0.0',
          installId: 'install-parts',
          grantedCapabilities: [],
          enabledParts: [],
        },
      ])
    );
    await vi.waitFor(() => {
      expect(registrationsOf(host, PARTS_PKG_ID)?.command).toBe(1);
      expect(registrationsOf(host, PARTS_PKG_ID)?.panel).toBe(0);
    });
    expect(host.sidePanelsFor('document')).toEqual([]);
    expect(await host.loadComponent('test.parts/board-panel')).toBeUndefined();

    await host.runCommand('test.parts/base-cmd');
    expect(baseCmd).toHaveBeenCalledTimes(1);
  });

  it('a component that throws renders the failure card in its own slot', async () => {
    const { host } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    const Broken = () => {
      throw new Error('render failed on purpose');
    };
    vi.spyOn(host, 'loadComponent').mockResolvedValueOnce(Broken);
    render(() => (
      <>
        <RenderedContribution
          host={host}
          contributionKey="test.control/control-settings"
          props={{}}
        />
        <RenderedContribution
          host={host}
          contributionKey="test.control/control-panel"
          props={{}}
        />
      </>
    ));
    expect(await screen.findByText(/extensionHost.failed/)).toBeTruthy();
    expect(await screen.findByTestId('control-panel')).toBeTruthy();
    expect(host.health(CONTROL_ID)?.lastErrorCode).toBe('RENDER_THREW');
  });
});

describe('enablement is profile-scoped', () => {
  it('a second profile has test.control off and keeps no registration of the first', async () => {
    const { host, spies, enablement, notifications } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    await host.runCommand('test.control/control-command');

    enablement.setEffectiveSet(profileSet('profile-b', []));
    await vi.waitFor(() => expect(host.health(CONTROL_ID)).toBeUndefined());

    expect(host.stats().liveRegistrations).toBe(0);
    expect(notifications.count()).toBe(0);
    expect(paletteTitles()).not.toContain(CONTROL_TITLE);
    expect(spies.deactivate).toHaveBeenCalledTimes(1);

    enablement.setEffectiveSet(profileSet('profile-a', [CONTROL_ENABLED]));
    await settled(host, CONTROL_ID, 'enabled');
    expect(registrationsOf(host, CONTROL_ID)?.command).toBe(1);
  });

  it('a host that starts in the second profile never registers test.control', async () => {
    const { host, loadControl } = createHarness(
      profileSet('profile-b', [THROWING_ENABLED])
    );
    await settled(host, THROWING_ID, 'enabled');
    expect(host.health(CONTROL_ID)).toBeUndefined();
    expect(paletteTitles()).not.toContain(CONTROL_TITLE);
    expect(loadControl).not.toHaveBeenCalled();
  });
});

describe('entry table', () => {
  it('an enabled version without a bundled row reports restart pending', async () => {
    const { host } = createHarness(
      profileSet('profile-a', [{ ...CONTROL_ENABLED, version: '2.0.0' }])
    );
    await settled(host, CONTROL_ID, 'failed');
    expect(host.health(CONTROL_ID)).toMatchObject({
      lastErrorCode: 'ENTRY_MISSING',
      restartPending: true,
    });
    expect(host.stats().liveRegistrations).toBe(0);
  });
});

describe('PackageBroker, settings, openBeside, session.updated, and chat cards', () => {
  it('all host event topics match EventName pattern (including session.updated)', () => {
    expect(HOST_EVENT_TOPICS).toContain('session.updated');
    for (const topic of HOST_EVENT_TOPICS) {
      expect(EVENT_NAME_PATTERN.test(topic), topic).toBe(true);
    }
  });

  it('delivers session.updated with agent-session subject and unsubscribes on disable', async () => {
    const { host, spies, sessionUpdates, enablement } = createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    expect(sessionUpdates.count()).toBe(1);

    sessionUpdates.push('sess-42', 'running');
    await vi.waitFor(() => expect(spies.notification).toHaveBeenCalledTimes(1));
    expect(spies.notification).toHaveBeenCalledWith(
      expect.objectContaining({
        name: 'session.updated',
        subject: { type: 'agent-session', id: 'sess-42', title: '' },
        payload: { sessionId: 'sess-42', status: 'running' },
      })
    );

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(sessionUpdates.count()).toBe(0);
  });

  it('checks permissions before network on Host.data and routes sessions.setTask under tasks.write', async () => {
    const { host, requests, setTransportHandler } = createHarness(
      profileSet('profile-a', [
        { ...CONTROL_ENABLED, grantedCapabilities: ['tasks.read'] },
      ])
    );
    await settled(host, CONTROL_ID, 'enabled');
    await host.ensureActive(CONTROL_ID, 'onCommand:control-command');
    const pkgHost = host.packageHost(CONTROL_ID)!;

    // Granted capability hits transport with host-bound profile/package/install.
    setTransportHandler(() => ({
      status: 200,
      body: {
        value: { ref: { type: 'task', id: 't1', title: 'T1' }, status: 'todo' },
      },
    }));
    const snap = await pkgHost.data.tasks.get('t1');
    expect(snap.status).toBe('todo');
    expect(requests).toHaveLength(1);
    expect(requests[0]?.path).toBe(
      '/profiles/profile-a/packages/test.control/calls'
    );
    expect(requests[0]?.body).toEqual({
      installId: 'install-control',
      method: 'tasks.get',
      args: ['t1'],
    });

    // Un-granted capability (`tasks.write`) is refused before hitting transport.
    await expect(
      pkgHost.data.sessions.setTask({ sessionId: 's1', taskId: 't1' })
    ).rejects.toMatchObject({
      code: 'permission_denied',
      capability: 'tasks.write',
    });
    expect(requests).toHaveLength(1);

    // Identity-spoofing arguments are refused before hitting transport.
    await expect(
      pkgHost.data.tasks.list({ projectId: 'p1', profileId: 'evil' } as never)
    ).rejects.toMatchObject({ code: 'invalid_input' });
    expect(requests).toHaveLength(1);
  });

  it('allows sessions.setTask when tasks.write is granted and routes unlink null through broker /calls', async () => {
    const { host, requests, setTransportHandler } = createHarness(
      profileSet('profile-a', [
        {
          ...CONTROL_ENABLED,
          grantedCapabilities: ['tasks.read', 'tasks.write', 'sessions.link'],
        },
      ])
    );
    await settled(host, CONTROL_ID, 'enabled');
    await host.ensureActive(CONTROL_ID, 'onCommand:control-command');
    const pkgHost = host.packageHost(CONTROL_ID)!;

    setTransportHandler(() => ({ status: 200, body: { value: { ok: true } } }));
    await pkgHost.data.sessions.setTask({ sessionId: 's-1', taskId: 't-9' });
    expect(requests[0]).toMatchObject({
      service: 'agent-harness',
      method: 'PUT',
      path: '/agent-sessions/s-1/task',
      body: { taskId: 't-9' },
    });

    await pkgHost.data.sessions.setTask({ sessionId: 's-1', taskId: null });
    expect(requests).toHaveLength(2);
    expect(requests[1]).toMatchObject({
      method: 'POST',
      path: expect.stringContaining('/calls'),
      body: {
        method: 'sessions.setTask',
        args: [{ sessionId: 's-1', taskId: null }],
      },
    });
  });

  it('supports Host.storage CRUD, Host.ui.openBeside, and Host.settings.set with cleanup', async () => {
    const { host, requests, openBeside, enablement, setTransportHandler } =
      createHarness();
    await settled(host, CONTROL_ID, 'enabled');
    await host.ensureActive(CONTROL_ID, 'onCommand:control-command');
    const pkgHost = host.packageHost(CONTROL_ID)!;

    // Storage get/set/list/delete scoped to profile + package + install.
    setTransportHandler((req) => {
      if (req.method === 'PUT' && req.path.includes('/storage/')) {
        return { status: 200, body: { revision: 1 } };
      }
      if (req.method === 'GET' && req.path.includes('/storage/missing')) {
        return { status: 404, body: { code: 'not_found' } };
      }
      if (req.method === 'GET' && req.path.includes('/storage/')) {
        return { status: 200, body: { value: { done: 2 }, revision: 1 } };
      }
      if (req.method === 'GET' && req.path.includes('/storage?')) {
        return { status: 200, body: { keys: ['tree/s1/t1'] } };
      }
      return { status: 200, body: {} };
    });
    expect(await pkgHost.storage.set('tree/s1/t1', { done: 2 })).toEqual({
      revision: 1,
    });
    expect(await pkgHost.storage.get('tree/s1/t1')).toEqual({
      value: { done: 2 },
      revision: 1,
    });
    expect(await pkgHost.storage.get('missing')).toBeUndefined();
    expect(await pkgHost.storage.list({ prefix: 'tree/' })).toEqual([
      'tree/s1/t1',
    ]);
    await pkgHost.storage.delete('tree/s1/t1');

    // ui.openBeside copies refs and calls host opener.
    const target = { type: 'agent-session' as const, id: 's-1', title: 'Run' };
    const beside = { type: 'task' as const, id: 't-1', title: 'Task' };
    await pkgHost.ui.openBeside(target, beside);
    expect(openBeside).toHaveBeenCalledWith(
      target,
      beside,
      expect.any(AbortSignal)
    );

    // settings.set persists via broker, updates get, and notifies listeners.
    const changed: string[] = [];
    pkgHost.settings.onChange((k) => changed.push(k));
    await pkgHost.settings.set('note', 'updated');
    expect(pkgHost.settings.get('note')).toBe('updated');
    expect(changed).toEqual(['note']);
    expect(
      requests.some(
        (r) => r.method === 'PUT' && r.path.includes('/settings/note')
      )
    ).toBe(true);
    await expect(pkgHost.settings.set('undeclared', 'x')).rejects.toMatchObject(
      {
        code: 'invalid_input',
      }
    );

    // After disable, storage, openBeside, and settings.set all reject with deactivated.
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    await expect(pkgHost.storage.get('tree/s1/t1')).rejects.toMatchObject({
      code: 'deactivated',
    });
    await expect(pkgHost.ui.openBeside(target, beside)).rejects.toMatchObject({
      code: 'deactivated',
    });
    await expect(pkgHost.settings.set('note', 'after')).rejects.toMatchObject({
      code: 'deactivated',
    });
  });

  it('validates and posts one AgentAction::Prompt for render:view chatCard via submitCardAnswer', async () => {
    const viewManifest: HostManifest = {
      ...CONTROL_MANIFEST,
      id: 'rox.interactive-answers',
      locales: { namespace: 'extInteractiveAnswers', supported: ['en', 'ru'] },
      permissions: [
        { capability: 'sessions.read', reasonKey: 'r1' },
        { capability: 'sessions.write', reasonKey: 'r2' },
      ],
      contributions: [
        {
          kind: 'agentTool',
          id: 'present',
          titleKey: 'toolTitle',
          description: 'Present a view.',
          hint: 'readonly',
          inputSchema: { type: 'object', properties: {} },
          requires: ['sessions.read'],
          handler: 'toolPresent',
        },
        {
          kind: 'chatCard',
          id: 'view-card',
          tool: 'present',
          render: 'view',
          answerSchema: {
            type: 'object',
            properties: {
              choiceId: { type: 'string', minLength: 1 },
              values: { type: 'array', items: { type: 'string' }, minItems: 1 },
            },
            required: ['choiceId', 'values'],
            additionalProperties: false,
          },
        },
      ],
    };
    const enabledView = {
      id: 'rox.interactive-answers',
      version: '1.0.0',
      installId: 'install-b06',
      grantedCapabilities: ['sessions.read', 'sessions.write'] as const,
    };
    const spies = createControlSpies();
    const enablement = createFakeEnablement(
      profileSet('profile-a', [enabledView])
    );
    const requests: BrokerRequest[] = [];
    let protectedSurface = false;
    const host = createRoot((dispose) => {
      const h = createExtensionHost({
        enablement: enablement.source,
        entries: [
          {
            id: 'rox.interactive-answers',
            version: '1.0.0',
            load: async () => ({ default: { handlers: {} } }),
          },
        ],
        manifests: [viewManifest],
        platform: 'web',
        commands: HOTKEY_COMMAND_SINK,
        translate: (ns, key) => `${ns}.${key}`,
        protectedSurface: () => protectedSurface,
        transport: {
          send: async (req) => {
            requests.push(req);
            return { status: 200, body: {} };
          },
        },
      });
      harnesses.push({
        host: h,
        spies,
        loadControl: vi.fn(),
        enablement,
        notifications: createFakeNotifications(),
        sessionUpdates: createFakeSessionUpdates(),
        errors: vi.fn(),
        requests,
        openBeside: vi.fn(),
        setProtectedSurface: (v) => {
          protectedSurface = v;
        },
        setTransportHandler: () => {},
        dispose,
      });
      return h;
    });
    await settled(host, 'rox.interactive-answers', 'enabled');

    // Schema mismatch is refused before hitting transport.
    await expect(
      host.submitCardAnswer('rox.interactive-answers/view-card', {
        sessionId: 's-1',
        turn: 2,
        cardId: 'card-1',
        value: { wrong: true },
      })
    ).rejects.toMatchObject({ code: 'invalid_input' });
    expect(requests).toHaveLength(0);

    // Protected surface refuses with forbidden.
    protectedSurface = true;
    await expect(
      host.submitCardAnswer('rox.interactive-answers/view-card', {
        sessionId: 's-1',
        turn: 2,
        cardId: 'card-1',
        value: { choiceId: 'plan', values: ['b'] },
      })
    ).rejects.toMatchObject({ code: 'forbidden' });
    protectedSurface = false;
    expect(requests).toHaveLength(0);

    // Render `ExtensionChatCard` with `render: view` and click send twice -> one POST.
    render(() => (
      <ExtensionHostContextProvider host={host}>
        <ExtensionChatCard
          callId="call-1"
          sessionId="s-1"
          turn={2}
          toolName="ext__rox_interactive_answers__present"
          input={{}}
          output={{
            text: 'fallback text',
            data: {
              cardId: 'card-1',
              view: { widgets: [{ kind: 'choice' }] },
              markdown: '# Plan',
            },
          }}
          running={false}
          fallback={<div data-testid="fallback">fallback</div>}
        />
      </ExtensionHostContextProvider>
    ));
    expect(await screen.findByTestId('dynamic-ui-compose')).toBeTruthy();
    const sendBtn = screen.getByTestId('mock-choice-send');
    fireEvent.click(sendBtn);
    fireEvent.click(sendBtn);

    await vi.waitFor(() => expect(sendBtn.textContent).toBe('sent'));
    expect(requests).toHaveLength(1);
    const expectedActionId = uuidV5('s-1:2:card-1', CARD_ANSWER_NAMESPACE);
    expect(requests[0]).toMatchObject({
      service: 'agent-harness',
      method: 'POST',
      path: '/agent-sessions/s-1/control',
      body: {
        type: 'prompt',
        actionId: expectedActionId,
        prompt: 'Card card-1 answered: {"choiceId":"plan","values":["b"]}',
      },
    });

    // Direct duplicate submitCardAnswer rejects with idempotency_key_reused, no 2nd POST.
    await expect(
      host.submitCardAnswer('rox.interactive-answers/view-card', {
        sessionId: 's-1',
        turn: 2,
        cardId: 'card-1',
        value: { choiceId: 'plan', values: ['b'] },
      })
    ).rejects.toMatchObject({ code: 'idempotency_key_reused' });
    expect(requests).toHaveLength(1);

    // Text version toggle shows Markdown fallback.
    fireEvent.click(screen.getByText('extensionHost.textVersionShow'));
    expect(await screen.findByTestId('dynamic-ui-md')).toBeTruthy();

    // Disabling switches to fallback.
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, 'rox.interactive-answers', 'disabled');
    expect(await screen.findByTestId('fallback')).toBeTruthy();
  });

  it('SDK HandlersOf splits web/server sides and createTestHost separates webModule/serverModule', async () => {
    const dualManifest = {
      manifestVersion: '0.1',
      id: 'rox.dual',
      publisher: { id: 'rox', name: 'Rox' },
      version: '0.1.0',
      display: { nameKey: 'n', summaryKey: 's', descriptionKey: 'd' },
      compatibility: {
        rox: { min: '2026.1.0.0', below: '2027.1.0.0' },
        sdk: { min: '0.1.0', below: '0.2.0' },
      },
      platforms: ['web'],
      locales: { namespace: 'extDual', supported: ['en', 'ru'] },
      execution: { kind: 'bundled', web: true, server: true },
      permissions: [
        { capability: 'tasks.write', reasonKey: 'r' },
        { capability: 'sessions.read', reasonKey: 'r' },
      ],
      settings: [
        {
          type: 'string',
          key: 'mode',
          labelKey: 'l',
          maxLength: 64,
          default: 'fast',
        },
      ],
      contributions: [
        { kind: 'command', id: 'run-cmd', titleKey: 'c', handler: 'runCmd' },
        {
          kind: 'agentTool',
          id: 'ping',
          titleKey: 't',
          description: 'Ping',
          hint: 'readonly',
          inputSchema: { type: 'object', properties: {} },
          requires: ['sessions.read'],
          handler: 'toolPing',
        },
      ],
      license: 'MIT',
      source: { kind: 'original' },
    } as const satisfies ExtensionManifest;

    // Type-level verification: WebHandlersOf asks only for `runCmd`; ServerHandlersOf asks only for `toolPing`.
    const webHandlers: WebHandlersOf<typeof dualManifest> = {
      runCmd: async (h) => {
        await h.settings.set('mode', 'deep');
        await h.ui.openBeside(fixtureRef('agent-session'), fixtureRef('task'));
        await h.data.sessions.setTask({ sessionId: 's1', taskId: 't1' });
      },
    };
    const serverHandlers: ServerHandlersOf<typeof dualManifest> = {
      toolPing: async () => ({ text: 'pong' }),
    };
    const webMod = defineExtension(dualManifest, { handlers: webHandlers });
    const serverMod = defineExtension<typeof dualManifest, 'server'>(
      dualManifest,
      {
        handlers: serverHandlers,
      }
    );

    // Web-only test host needs no server stand-ins.
    const webOnly = createTestHost({
      manifest: dualManifest as unknown as ExtensionManifest,
      webModule: webMod,
      data: { 'sessions.setTask': (async () => {}) as never },
    });
    await webOnly.activate();
    expect(webOnly.registrations()).toMatchObject({ command: 1, agentTool: 0 });
    await webOnly.runCommand('run-cmd');
    expect(webOnly.settingsSnapshot()).toEqual({ mode: 'deep' });
    expect(webOnly.calls().map((c) => c.method)).toEqual([
      'settings.set',
      'ui.openBeside',
      'sessions.setTask',
    ]);
    await webOnly.deactivate();

    // Combined webModule + serverModule activates both sides cleanly.
    const both = createTestHost({
      manifest: dualManifest as unknown as ExtensionManifest,
      webModule: webMod,
      serverModule: serverMod,
    });
    await both.activate();
    expect(both.registrations()).toMatchObject({ command: 1, agentTool: 1 });
    expect(await both.callAgentTool('ping', {})).toEqual({ text: 'pong' });
    await both.deactivate();
  });
});

describe('styleSlot and sidebarGroup surfaces', () => {
  function fakeSurface(initial: Record<string, string> = {}) {
    const props = new Map(Object.entries(initial));
    const surface: StyleTargetSurface = {
      getPropertyValue: (name) => props.get(name) ?? '',
      setProperty: (name, value) => {
        props.set(name, value);
      },
      removeProperty: (name) => {
        props.delete(name);
      },
    };
    return { props, surface };
  }

  const items = [
    { type: 'agent-session' as const, id: 's1', title: 'S1' },
    { type: 'agent-session' as const, id: 's2', title: 'S2' },
  ];

  it('registers both kinds with the flag off but changes nothing on screen', async () => {
    const { props, surface } = fakeSurface();
    const { host, loadControl } = createHarness(undefined, {
      surfacesEnabled: () => false,
      styleSurface: surface,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(registrationsOf(host, CONTROL_ID)).toMatchObject({
      styleSlot: 1,
      sidebarGroup: 1,
    });
    expect(props.size).toBe(0);
    expect(host.appliedStyleSlots()).toEqual([]);
    expect(await host.sidebarGroupsFor('conversations', items)).toEqual({
      groups: [],
      bulkActions: [],
    });
    expect(loadControl).not.toHaveBeenCalled();
  });

  it('writes static tokens with the flag on and restores the prior value on disable', async () => {
    const { props, surface } = fakeSurface({ '--rox-chat-bg': '#ffffff' });
    const { host, enablement } = createHarness(undefined, {
      surfacesEnabled: () => true,
      styleSurface: surface,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(props.get('--rox-chat-bg')).toBe('transparent');
    expect(host.appliedStyleSlots()).toEqual(['test.control/control-style']);

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(props.get('--rox-chat-bg')).toBe('#ffffff');
    expect(host.appliedStyleSlots()).toEqual([]);
    expect(host.stats().liveRegistrations).toBe(0);
  });

  it('removes a token that did not exist before, and follows the flag', async () => {
    const { props, surface } = fakeSurface();
    const [enabled, setEnabled] = createSignal(true);
    const { host, enablement } = createHarness(undefined, {
      surfacesEnabled: enabled,
      styleSurface: surface,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(props.get('--rox-chat-bg')).toBe('transparent');

    setEnabled(false);
    expect(props.has('--rox-chat-bg')).toBe(false);
    setEnabled(true);
    expect(props.get('--rox-chat-bg')).toBe('transparent');

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(props.has('--rox-chat-bg')).toBe(false);
  });

  it('projects sidebar groups through the package and drops them on disable', async () => {
    const { host, enablement } = createHarness(undefined, {
      surfacesEnabled: () => true,
    });
    await settled(host, CONTROL_ID, 'enabled');
    const projected = await host.sidebarGroupsFor('conversations', items);
    expect(projected.groups).toEqual([
      { id: 'control-group', label: 'Control', itemIds: ['s1', 's2'] },
    ]);
    expect((await host.sidebarGroupsFor('tasks', items)).groups).toHaveLength(
      0
    );

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(
      (await host.sidebarGroupsFor('conversations', items)).groups
    ).toEqual([]);
    expect(registrationsOf(host, CONTROL_ID)?.sidebarGroup).toBe(0);
  });
});

describe('composer sources', () => {
  it('lists a source by role and returns its checked rows', async () => {
    const { host, enablement } = createHarness(undefined, {
      surfacesEnabled: () => true,
    });
    await settled(host, CONTROL_ID, 'enabled');
    const key = `${CONTROL_ID}/control-plus`;
    expect(host.composerSourcesFor('plus').map((row) => row.key)).toEqual([
      key,
    ]);
    expect(host.composerSourcesFor('mention')).toEqual([]);
    await expect(
      host.queryComposerSource(key, { role: 'plus', query: '' })
    ).resolves.toEqual({
      ok: true,
      rows: [
        { id: 'note', label: 'Note' },
        {
          id: 'spec',
          label: 'Spec',
          insert: { kind: 'link', href: 'https://example.com/spec' },
        },
      ],
    });

    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(host.composerSourcesFor('plus')).toEqual([]);
    expect(registrationsOf(host, CONTROL_ID)?.composerSource).toBe(0);
  });

  it('lists nothing while the surfaces flag is off', async () => {
    const { host } = createHarness(undefined, {
      surfacesEnabled: () => false,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.composerSourcesFor('plus')).toEqual([]);
    await expect(
      host.queryComposerSource(`${CONTROL_ID}/control-plus`, {
        role: 'plus',
        query: '',
      })
    ).resolves.toEqual({ ok: false });
  });
});

describe('document providers', () => {
  const file = {
    read: async () => ({ bytes: new ArrayBuffer(0), version: 1 }),
    write: async () => ({ saved: 2 }),
  };
  const open = (
    host: ExtensionHost,
    canEdit: boolean,
    fileType = 'od-design'
  ) =>
    render(() => (
      <ExtensionHostContextProvider host={host}>
        <DocumentProviderHost
          documentId="d1"
          name="Design"
          fileType={fileType}
          canEdit={canEdit}
          file={file}
          builtin={() => <p data-testid="builtin-preview">builtin</p>}
        />
      </ExtensionHostContextProvider>
    ));

  it('opens a declared file type in edit mode only with edit rights and documents.write', async () => {
    const writer = {
      ...CONTROL_ENABLED,
      grantedCapabilities: [
        'tasks.read',
        'documents.read',
        'documents.write',
      ] as const,
    };
    const { host } = createHarness(profileSet('profile-a', [writer]), {
      surfacesEnabled: () => true,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.documentProviderFor('od-design')).toMatchObject({
      row: { key: `${CONTROL_ID}/control-documents` },
      format: { fileType: 'od-design', version: 1 },
      canWrite: true,
    });
    expect(host.documentProviderFor('docx')).toBeUndefined();

    open(host, true);
    expect((await screen.findByTestId('control-document')).textContent).toBe(
      'edit'
    );
    cleanup();
    open(host, false);
    expect((await screen.findByTestId('control-document')).textContent).toBe(
      'preview'
    );
    cleanup();
    open(host, true, 'zip');
    expect(screen.getByTestId('builtin-preview')).toBeTruthy();
  });

  it('previews without documents.write, with the surfaces flag on or off', async () => {
    const reader = {
      ...CONTROL_ENABLED,
      grantedCapabilities: ['tasks.read', 'documents.read'] as const,
    };
    const { host } = createHarness(profileSet('profile-a', [reader]), {
      surfacesEnabled: () => true,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.documentProviderFor('od-design')?.canWrite).toBe(false);
    open(host, true);
    expect((await screen.findByTestId('control-document')).textContent).toBe(
      'preview'
    );
    cleanup();

    const { host: flagOff } = createHarness(profileSet('profile-a', [reader]), {
      surfacesEnabled: () => false,
    });
    await settled(flagOff, CONTROL_ID, 'enabled');
    expect(flagOff.documentProviderFor('od-design')?.canWrite).toBe(false);
    open(flagOff, true);
    expect((await screen.findByTestId('control-document')).textContent).toBe(
      'preview'
    );
    expect(screen.queryByTestId('builtin-preview')).toBeNull();
  });
});

describe('on-demand task runs', () => {
  type Run = {
    signal: AbortSignal;
    input: unknown;
    progress: (fraction: number, label?: string) => void;
  };
  /** The control task waits until the test settles it. */
  const startable = async () => {
    const harness = createHarness();
    await settled(harness.host, CONTROL_ID, 'enabled');
    expect(await harness.host.ensureActive(CONTROL_ID, 'onEnabled')).toBe(true);
    const runs: { run: Run; resolve: (v: unknown) => void }[] = [];
    harness.spies.task.mockImplementation((_host: unknown, run: Run) => {
      const { promise, resolve } = Promise.withResolvers<unknown>();
      runs.push({ run, resolve });
      return promise;
    });
    const tasks = harness.host.packageHost(CONTROL_ID)!.tasks!;
    return { ...harness, tasks, runs };
  };

  it('runs past the handler cap, reports progress and survives a remount by key', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      const { host, tasks, runs } = await startable();
      const seen: string[] = [];
      const stop = host.watchTaskRun(CONTROL_ID, 'call-1', (run) =>
        seen.push(run.state.status)
      );
      const first = tasks.start('control-task', 'call-1', { deck: 'q3' });
      await vi.waitFor(() => expect(runs).toHaveLength(1));
      expect(runs[0]!.run.input).toEqual({ deck: 'q3' });

      runs[0]!.run.progress(0.4, 'Slides');
      expect(host.taskRun(CONTROL_ID, 'call-1')?.state).toEqual({
        status: 'running',
        progress: 0.4,
        label: 'Slides',
      });
      // Longer than the 10 s handler cap and the 30 s tool-call limit.
      await vi.advanceTimersByTimeAsync(45_000);
      // A card mounted again with the same key reconnects, it does not restart.
      expect(tasks.start('control-task', 'call-1').runId).toBe(first.runId);
      expect(runs).toHaveLength(1);

      runs[0]!.resolve({ slides: 12 });
      await vi.waitFor(() =>
        expect(host.taskRun(CONTROL_ID, 'call-1')?.state).toEqual({
          status: 'done',
          result: { slides: 12 },
        })
      );
      expect(tasks.start('control-task', 'call-1').runId).toBe(first.runId);
      expect(seen).toEqual(['running', 'running', 'done']);
      stop();
    } finally {
      vi.useRealTimers();
    }
  });

  it('cancels from the status line, ignores the late result and starts again', async () => {
    const { host, tasks, runs } = await startable();
    const first = tasks.start('control-task', 'call-2');
    await vi.waitFor(() => expect(runs).toHaveLength(1));
    render(() => (
      <TaskRunStatus host={host} packageId={CONTROL_ID} runKey="call-2" />
    ));
    expect(screen.getByRole('status')).toBeTruthy();
    fireEvent.click(screen.getByRole('button'));
    expect(runs[0]!.run.signal.aborted).toBe(true);
    expect(host.taskRun(CONTROL_ID, 'call-2')?.state.status).toBe('cancelled');
    expect(screen.queryByRole('status')).toBeNull();

    runs[0]!.resolve('late');
    await Promise.resolve();
    expect(host.taskRun(CONTROL_ID, 'call-2')?.state.status).toBe('cancelled');

    expect(tasks.start('control-task', 'call-2').runId).not.toBe(first.runId);
    await vi.waitFor(() => expect(runs).toHaveLength(2));
  });

  it('fails an unknown task and cancels running runs when the package turns off', async () => {
    const { host, tasks, runs, enablement } = await startable();
    tasks.start('no-such-task', 'call-3');
    await vi.waitFor(() =>
      expect(host.taskRun(CONTROL_ID, 'call-3')?.state).toEqual({
        status: 'failed',
        reason: 'not_found',
      })
    );

    tasks.start('control-task', 'call-4');
    await vi.waitFor(() => expect(runs).toHaveLength(1));
    const seen: string[] = [];
    host.watchTaskRun(CONTROL_ID, 'call-4', (run) =>
      seen.push(run.state.status)
    );
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await vi.waitFor(() => expect(seen).toEqual(['cancelled']));
    expect(runs[0]!.run.signal.aborted).toBe(true);
    // The results of an activation are forgotten with it.
    expect(host.taskRun(CONTROL_ID, 'call-4')).toBeUndefined();
    expect(() => tasks.start('control-task', 'call-5')).toThrow();
  });

  it('drops the watchers of an activation when the package turns off', async () => {
    const { host, tasks, runs, enablement } = await startable();
    const stale = vi.fn();
    tasks.watch('call-7', stale);
    enablement.setEffectiveSet(profileSet('profile-a', []));
    enablement.setEffectiveSet(profileSet('profile-a', [CONTROL_ENABLED]));
    await settled(host, CONTROL_ID, 'enabled');
    expect(await host.ensureActive(CONTROL_ID, 'onEnabled')).toBe(true);
    host.packageHost(CONTROL_ID)!.tasks!.start('control-task', 'call-7');
    await vi.waitFor(() => expect(runs).toHaveLength(1));
    expect(stale).not.toHaveBeenCalled();
  });

  it('shows the result in the chat card that started the run, also after it was closed and opened again', async () => {
    const { host, runs } = await startable();
    const card = () =>
      render(() => (
        <ExtensionHostContextProvider host={host}>
          <ExtensionChatCard
            toolName={agentToolName(CONTROL_ID, 'control-tool')}
            callId="call-6"
            input={{}}
            output={{ task: true }}
            running={false}
            fallback={<p>fallback</p>}
          />
        </ExtensionHostContextProvider>
      ));
    card();
    await vi.waitFor(() => expect(runs).toHaveLength(1));
    expect(screen.getByRole('status')).toBeTruthy();
    // The chat is closed while the operation runs, then opened again.
    cleanup();
    card();
    expect(screen.getByRole('status')).toBeTruthy();
    expect(runs).toHaveLength(1);
    runs[0]!.resolve('deck ready');
    await vi.waitFor(() =>
      expect(screen.getByTestId('control-card').textContent).toBe('deck ready')
    );
    expect(screen.queryByRole('status')).toBeNull();
  });
});

describe('slot places and content transforms', () => {
  const TASK_CARD_KEY = `${CONTROL_ID}/control-task-card`;
  const withHolder = (holders: Record<string, string>) => {
    const state = profileSet('profile-a', [CONTROL_ENABLED]);
    if (state.status !== 'ready') throw new Error('ready');
    return { ...state, set: { ...state.set, slotHolders: holders } };
  };

  it('looks up the qualified holder first, then the whole place', () => {
    const holders = {
      'chat-code-block:sql': 'p.a/sql',
      'chat-code-block': 'p.b/any',
    };
    expect(holderKeyFor(holders, 'chat-code-block', 'sql')).toBe('p.a/sql');
    expect(holderKeyFor(holders, 'chat-code-block', 'ts')).toBe('p.b/any');
    expect(holderKeyFor(undefined, 'chat-code-block')).toBeUndefined();
  });

  it('mounts the holder the service picked, never one the client picks', async () => {
    const { host, enablement } = createHarness(
      withHolder({ 'task-card': TASK_CARD_KEY }),
      { surfacesEnabled: () => true }
    );
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.slots.holderFor('task-card')?.key).toBe(TASK_CARD_KEY);

    // A holder key naming a package this tab has not registered shows the built-in view.
    enablement.setEffectiveSet(withHolder({ 'task-card': 'p.other/card' }));
    await vi.waitFor(() =>
      expect(host.slots.holderFor('task-card')).toBeUndefined()
    );
    // Without a holder entry the place is the host's own.
    enablement.setEffectiveSet(withHolder({}));
    await vi.waitFor(() =>
      expect(host.slots.holderFor('task-card')).toBeUndefined()
    );
  });

  it('shows the built-in view while the surfaces flag is off', async () => {
    const { host } = createHarness(withHolder({ 'task-card': TASK_CARD_KEY }), {
      surfacesEnabled: () => false,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(registrationsOf(host, CONTROL_ID)?.slot).toBe(1);
    expect(host.slots.holderFor('task-card')).toBeUndefined();
    expect(host.slots.transformRowsFor('task-list')).toEqual([]);
  });

  it('turns off only the slot after five render errors, until a new generation', async () => {
    const holders = { 'task-card': TASK_CARD_KEY };
    const { host, enablement, spies } = createHarness(withHolder(holders), {
      surfacesEnabled: () => true,
    });
    await settled(host, CONTROL_ID, 'enabled');
    for (let i = 0; i < 5; i++) {
      host.slots.reportSlotError(TASK_CARD_KEY, new Error('render'));
    }
    expect(host.slots.isOff(TASK_CARD_KEY)).toBe(true);
    expect(host.slots.holderFor('task-card')).toBeUndefined();
    expect(host.health(CONTROL_ID)?.lastErrorCode).toBe('RENDER_THREW');
    // The package stays live: its command still runs.
    expect(host.health(CONTROL_ID)?.state).not.toBe('suspended');
    await host.runCommand(`${CONTROL_ID}/control-command`);
    expect(spies.command).toHaveBeenCalledTimes(1);
    // The service's choice does not move.
    const current = enablement.source.effectiveSet();
    expect(current.status === 'ready' && current.set.slotHolders).toEqual(
      holders
    );

    // A new generation of the package mounts the holder again.
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    enablement.setEffectiveSet(withHolder(holders));
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.slots.isOff(TASK_CARD_KEY)).toBe(false);
    expect(host.slots.holderFor('task-card')?.key).toBe(TASK_CARD_KEY);
  });

  it('lists additive rows in key order and none after disable', async () => {
    const { host, enablement } = createHarness(undefined, {
      surfacesEnabled: () => true,
    });
    await settled(host, CONTROL_ID, 'enabled');
    expect(host.slots.transformRowsFor('task-list').map((r) => r.key)).toEqual([
      `${CONTROL_ID}/control-transform`,
    ]);
    expect(host.slots.rowsFor('status-bar-item')).toEqual([]);
    enablement.setEffectiveSet(profileSet('profile-a', []));
    await settled(host, CONTROL_ID, 'disabled');
    expect(host.slots.transformRowsFor('task-list')).toEqual([]);
    expect(host.stats().liveRegistrations).toBe(0);
  });

  const tasks = [
    { id: 't1', status: 'todo', priority: 'high' },
    { id: 't2', status: 'done', priority: 'low' },
    { id: 't3', status: 'todo', priority: 'low' },
  ];
  const transformRow = (
    packageId: string,
    ops: TransformRow['contribution']['ops']
  ): TransformRow => ({
    key: `${packageId}/t`,
    packageId,
    contribution: {
      kind: 'contentTransform',
      id: 't',
      titleKey: 'title',
      target: 'task-list',
      ops,
    },
  });
  type Task = (typeof tasks)[number];
  const apply = (
    rows: TransformRow[],
    extra: Partial<Parameters<typeof applyTransforms<Task>>[0]> = {}
  ) =>
    applyTransforms<Task>({
      rows,
      items: tasks,
      idOf: (task) => task.id,
      read: (task, field) => (task as Record<string, unknown>)[field],
      translate: (_row, key) => key,
      showHidden: false,
      onViolation: () => {},
      ...extra,
    });

  it('hides, badges and orders without touching the items', () => {
    const view = apply([
      transformRow('p.b', [
        { op: 'sortBy', field: 'priority', descending: true },
      ]),
      transformRow('p.a', [
        { op: 'hideWhere', when: { field: 'status', values: ['done'] } },
        {
          op: 'badgeWhere',
          when: { field: 'priority', values: ['high'] },
          labelKey: 'hot',
        },
      ]),
    ]);
    // p.a runs before p.b: key order, not input order.
    expect(view.items.map((task) => task.id)).toEqual(['t3', 't1']);
    expect(view.hidden).toEqual([{ packageId: 'p.a', count: 1 }]);
    expect(view.decoration('t1')?.badges).toEqual(['hot']);
    expect(tasks).toHaveLength(3);

    const shown = apply(
      [
        transformRow('p.a', [
          { op: 'hideWhere', when: { field: 'status', values: ['done'] } },
        ]),
      ],
      { showHidden: true }
    );
    expect(shown.items.map((task) => task.id)).toEqual(['t1', 't2', 't3']);
    expect(shown.hidden).toEqual([]);
  });

  it('drops a result with an id outside the input and charges the contribution', () => {
    const onViolation = vi.fn();
    const broken = (): TransformOutput => ({
      ids: ['t1', 'ghost'],
      hidden: [],
      decorations: {},
    });
    const view = apply(
      [transformRow('p.a', [{ op: 'groupBy', field: 'status' }])],
      { onViolation, run: broken }
    );
    expect(view.items.map((task) => task.id)).toEqual(['t1', 't2', 't3']);
    expect(onViolation).toHaveBeenCalledTimes(1);
    expect(onViolation).toHaveBeenCalledWith('p.a/t');
  });
});
