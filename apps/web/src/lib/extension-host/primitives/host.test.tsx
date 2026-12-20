/**
 * @vitest-environment jsdom
 */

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
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createRoot, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ExtensionHostContextProvider } from '../context/extension-host-context';
import {
  CONTRIBUTION_KINDS,
  EVENT_NAME_PATTERN,
  type ExtensionEntry,
  HOST_EVENT_TOPICS,
  type HostManifest,
} from '../core/types';
import { CARD_ANSWER_NAMESPACE, uuidV5 } from '../core/uuid-v5';
import { HOTKEY_COMMAND_SINK } from '../hotkey-command-sink';
import {
  CONTROL_ENABLED,
  CONTROL_ID,
  CONTROL_MANIFEST,
  type ControlSpies,
  controlEntries,
  createControlSpies,
  createFakeEnablement,
  createFakeNotifications,
  createFakeSessionUpdates,
  profileSet,
  THROWING_ENABLED,
  THROWING_ID,
  THROWING_MANIFEST,
} from '../tests/control-package';
import { ExtensionChatCard } from '../views/extension-chat-card';
import { RenderedContribution } from '../views/rendered-contribution';
import type { BrokerRequest, BrokerResponse, BrokerTransport } from './broker';
import { createExtensionHost, type ExtensionHost } from './host';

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
  extra?: { manifests?: HostManifest[]; entries?: ExtensionEntry[] }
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
      openBeside,
      protectedSurface: () => protectedSurface,
      reportError: errors,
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

describe('test.control registers in all nine kinds', () => {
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

  it('allows sessions.setTask when tasks.write is granted and refuses unlink null with host_unavailable', async () => {
    const { host, requests, setTransportHandler } = createHarness(
      profileSet('profile-a', [
        {
          ...CONTROL_ENABLED,
          grantedCapabilities: ['tasks.read', 'tasks.write'],
        },
      ])
    );
    await settled(host, CONTROL_ID, 'enabled');
    await host.ensureActive(CONTROL_ID, 'onCommand:control-command');
    const pkgHost = host.packageHost(CONTROL_ID)!;

    setTransportHandler(() => ({ status: 200, body: {} }));
    await pkgHost.data.sessions.setTask({ sessionId: 's-1', taskId: 't-9' });
    expect(requests[0]).toMatchObject({
      service: 'agent-harness',
      method: 'PUT',
      path: '/agent-sessions/s-1/task',
      body: { taskId: 't-9' },
    });

    await expect(
      pkgHost.data.sessions.setTask({ sessionId: 's-1', taskId: null })
    ).rejects.toMatchObject({ code: 'host_unavailable' });
    expect(requests).toHaveLength(1);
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
    expect(openBeside).toHaveBeenCalledWith(target, beside);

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
