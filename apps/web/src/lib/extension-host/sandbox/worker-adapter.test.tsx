/**
 * @vitest-environment jsdom
 */
import nativeThemeCheck from '@app/extensions/rox.theme-check';
import themeCheckManifest from '@app/extensions/rox.theme-check/rox-extension.json';
import { themeCheckWorker } from '@app/extensions/rox.theme-check/worker-definition';
import {
  type Capability,
  exposeWorkerExtension,
  type Host,
  type HostToWorkerMessage,
  type ObjectRef,
  type SandboxUiNode,
  type WorkerExtensionDefinition,
  type WorkerGuestHandle,
} from '@rox-one/extension-sdk';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ExtensionHostContextProvider } from '../context/extension-host-context';
import { HOST_TIME_CAP_MS } from '../core/rules';
import {
  CONTRIBUTION_KINDS,
  type EnabledPackage,
  type HostManifest,
} from '../core/types';
import type {
  BrokerRequest,
  BrokerResponse,
  BrokerTransport,
} from '../primitives/broker';
import { createExtensionHost, type ExtensionHost } from '../primitives/host';
import {
  createFakeCommands,
  createFakeEnablement,
  createFakeNotifications,
  profileSet,
} from '../tests/control-package';
import { AdditiveSlot, ExclusiveSlot } from '../views/extension-slot';
import { RenderedContribution } from '../views/rendered-contribution';
import { bindBuiltInWorkerEntry } from './built-in-worker';
import {
  createMessagePortConnection,
  createWorkerExtensionEntry,
  validateSandboxBundleUrl,
  verifySandboxBundleIntegrity,
  type WorkerExtensionEntry,
  type WorkerExtensionEntryOptions,
} from './worker-adapter';

const RUNTIME_PKG_ID = 'ext.runtime-partner';
const RUNTIME_VERSION = '1.2.0';

const RUNTIME_MANIFEST: HostManifest = {
  manifestVersion: '0.2',
  id: RUNTIME_PKG_ID,
  publisher: { id: 'partner', name: 'Partner' },
  version: RUNTIME_VERSION,
  display: {
    nameKey: 'name',
    summaryKey: 'summary',
    descriptionKey: 'description',
  },
  compatibility: {
    rox: { min: '2026.1.0.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.3.0' },
  },
  platforms: ['web', 'desktop'],
  locales: { namespace: 'extRuntimePartner', supported: ['en'] },
  permissions: [
    { capability: 'tasks.read', reasonKey: 'readTasksReason' },
    {
      capability: 'tasks.write',
      reasonKey: 'writeTasksReason',
      optional: true,
    },
  ],
  settings: [
    {
      type: 'string',
      key: 'badgePrefix',
      labelKey: 'badgePrefixLabel',
      maxLength: 40,
      default: 'Partner',
    },
  ],
  license: 'MIT',
  source: { kind: 'original' },
  contributions: [
    {
      kind: 'command',
      id: 'sync-tasks',
      titleKey: 'syncTasksTitle',
      handler: 'syncTasksCommand',
    },
    {
      kind: 'command',
      id: 'attempt-write',
      titleKey: 'attemptWriteTitle',
      handler: 'attemptWriteCommand',
    },
    {
      kind: 'command',
      id: 'smuggle-identity',
      titleKey: 'smuggleIdentityTitle',
      handler: 'smuggleIdentityCommand',
    },
    {
      kind: 'objectAction',
      id: 'inspect-objects',
      titleKey: 'inspectObjectsTitle',
      objectTypes: ['task'],
      selection: 'multiple',
      handler: 'inspectObjectsAction',
    },
    {
      kind: 'eventHandler',
      id: 'notify-watcher',
      events: ['notification.received'],
      runsOn: 'web',
      handler: 'onNotificationEvent',
    },
    {
      kind: 'slot',
      id: 'header-badge',
      titleKey: 'headerBadgeTitle',
      slot: 'object-header-badge',
      mode: 'additive',
      objectTypes: ['task'],
      handler: 'renderHeaderBadge',
    },
    {
      kind: 'slot',
      id: 'custom-task-card',
      titleKey: 'customTaskCardTitle',
      slot: 'task-card',
      mode: 'exclusive',
      handler: 'renderCustomTaskCard',
    },
    {
      kind: 'panel',
      id: 'inspector-panel',
      titleKey: 'inspectorPanelTitle',
      placement: 'side-panel',
      objectTypes: ['task'],
      handler: 'renderInspectorPanel',
    },
  ],
};

function runtimeEnabled(
  grantedCapabilities: readonly Capability[] = ['tasks.read']
): EnabledPackage {
  return {
    id: RUNTIME_PKG_ID,
    version: RUNTIME_VERSION,
    installId: 'install-runtime-1',
    grantedCapabilities,
  };
}

async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const digest = await crypto.subtle.digest('SHA-256', copy.buffer);
  return Array.from(new Uint8Array(digest), (b) =>
    b.toString(16).padStart(2, '0')
  ).join('');
}

async function sha256Sri(bytes: Uint8Array): Promise<string> {
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const digest = await crypto.subtle.digest('SHA-256', copy.buffer);
  const binary = String.fromCharCode(...new Uint8Array(digest));
  return `sha256-${btoa(binary)}`;
}

type TestHarness = {
  host: ExtensionHost;
  enablement: ReturnType<typeof createFakeEnablement>;
  commands: ReturnType<typeof createFakeCommands>;
  notifications: ReturnType<typeof createFakeNotifications>;
  brokerRequests: BrokerRequest[];
  setBrokerHandler: (
    fn: (req: BrokerRequest) => BrokerResponse | Promise<BrokerResponse>
  ) => void;
  dispose: () => Promise<void>;
};

const activeHarnesses: TestHarness[] = [];
const activeGuests: WorkerGuestHandle[] = [];

function createSandboxHarness(
  initialPackages: readonly EnabledPackage[] = [],
  slotHolders?: Readonly<Record<string, string>>,
  builtIn?: Pick<
    Parameters<typeof createExtensionHost>[0],
    'entries' | 'manifests' | 'openPanel' | 'settings'
  >
): TestHarness {
  const enablement = createFakeEnablement({
    status: 'ready',
    set: {
      identity: { userId: 'user-1', teamId: 'team-1', profileId: 'profile-1' },
      packages: initialPackages,
      ...(slotHolders ? { slotHolders } : {}),
    },
  });
  const commands = createFakeCommands();
  const notifications = createFakeNotifications();
  const brokerRequests: BrokerRequest[] = [];
  let brokerHandler: (
    req: BrokerRequest
  ) => BrokerResponse | Promise<BrokerResponse> = () => ({
    status: 200,
    body: {
      value: [
        {
          ref: { type: 'task', id: 'task-1', title: 'Audit Worker Sandbox' },
          status: 'in_progress',
        },
      ],
    },
  });

  const transport: BrokerTransport = {
    send: async (request) => {
      brokerRequests.push(request);
      return brokerHandler(request);
    },
  };

  let disposeRoot = () => {};
  const host = createRoot((dispose) => {
    disposeRoot = dispose;
    return createExtensionHost({
      enablement: enablement.source,
      entries: [],
      manifests: [],
      platform: 'web',
      commands: commands.sink,
      translate: (ns, key) => `${ns}.${key}`,
      notifications: notifications.feed,
      transport,
      surfacesEnabled: () => true,
      ...builtIn,
    });
  });
  const harness: TestHarness = {
    host,
    enablement,
    commands,
    notifications,
    brokerRequests,
    setBrokerHandler: (fn) => {
      brokerHandler = fn;
    },
    dispose: async () => {
      await host.dispose();
      disposeRoot();
    },
  };
  activeHarnesses.push(harness);
  return harness;
}

function createChannelTransport(
  definitionFactory: () => WorkerExtensionDefinition
) {
  let spawnCount = 0;
  let terminateCount = 0;
  const guests: WorkerGuestHandle[] = [];

  const transportFactory: NonNullable<
    WorkerExtensionEntryOptions['transportFactory']
  > = () => {
    spawnCount += 1;
    const channel = new MessageChannel();
    const guest = exposeWorkerExtension(definitionFactory(), {
      endpoint: channel.port2,
    });
    guests.push(guest);
    activeGuests.push(guest);
    return createMessagePortConnection(channel.port1, {
      onTerminate: () => {
        terminateCount += 1;
        guest.dispose();
      },
    });
  };

  return {
    transportFactory,
    spawnCount: () => spawnCount,
    terminateCount: () => terminateCount,
    guests,
  };
}

function createRuntimeEntry(
  definitionFactory: () => WorkerExtensionDefinition,
  overrides?: Partial<WorkerExtensionEntryOptions>
): {
  entry: WorkerExtensionEntry;
  spawnCount: () => number;
  terminateCount: () => number;
  guests: WorkerGuestHandle[];
} {
  const channelTransport = createChannelTransport(definitionFactory);
  const entry = createWorkerExtensionEntry({
    id: RUNTIME_PKG_ID,
    version: RUNTIME_VERSION,
    bundleUrl: 'https://plugins.rox.local/ext.runtime-partner/1.2.0/worker.js',
    urlPolicy: {
      baseOrigin: 'https://app.rox.local',
      allowedOrigins: ['https://plugins.rox.local'],
    },
    manifest: RUNTIME_MANIFEST,
    transportFactory: channelTransport.transportFactory,
    ...overrides,
  });
  return {
    entry,
    spawnCount: channelTransport.spawnCount,
    terminateCount: channelTransport.terminateCount,
    guests: channelTransport.guests,
  };
}

afterEach(async () => {
  cleanup();
  while (activeHarnesses.length > 0) {
    const harness = activeHarnesses.pop();
    if (harness) await harness.dispose();
  }
  while (activeGuests.length > 0) {
    const guest = activeGuests.pop();
    guest?.dispose();
  }
  vi.unstubAllGlobals();
});

function stubThemeCheckWorker(definition: WorkerExtensionDefinition) {
  const spawned = vi.fn();
  const terminated = vi.fn();
  const messages: HostToWorkerMessage[] = [];
  vi.stubGlobal(
    'Worker',
    class extends EventTarget {
      readonly channel = new MessageChannel();
      readonly guest = exposeWorkerExtension(definition, {
        endpoint: this.channel.port2,
      });

      constructor(url: string, options: WorkerOptions) {
        super();
        spawned(url, options);
        this.channel.port1.onmessage = (event) =>
          this.dispatchEvent(new MessageEvent('message', { data: event.data }));
      }

      postMessage(message: HostToWorkerMessage) {
        messages.push(message);
        this.channel.port1.postMessage(message);
      }

      terminate() {
        this.guest.dispose();
        this.channel.port1.close();
        this.channel.port2.close();
        terminated();
      }
    }
  );
  return { spawned, terminated, messages };
}

const { id: themeCheckId, version: themeCheckVersion } = themeCheckManifest;
const themeCheckEnabled: EnabledPackage = {
  id: themeCheckId,
  version: themeCheckVersion,
  installId: 'theme-check-install',
  grantedCapabilities: ['profile.read'],
};
const themeCheckCommand = `${themeCheckId}/open-theme-check`;

describe('bundled Theme Check Worker', () => {
  it('keeps settings and grants native while the command opens the panel', async () => {
    const { spawned, terminated, messages } =
      stubThemeCheckWorker(themeCheckWorker);
    const openPanel = vi.fn();
    const onNativeActivate = vi.fn<(host: Host) => void>();
    let threshold = 'aaa-70';
    const row = {
      id: themeCheckId,
      version: themeCheckVersion,
      bundleUrl: 'https://example.invalid/not-a-bundled-script.js',
      async load() {
        return {
          default: {
            ...nativeThemeCheck,
            activate(host: Host) {
              onNativeActivate(host);
              return nativeThemeCheck.activate?.(host);
            },
          },
        };
      },
    };
    const { host, enablement, brokerRequests } = createSandboxHarness(
      [],
      undefined,
      {
        entries: [bindBuiltInWorkerEntry(row)],
        manifests: [themeCheckManifest as unknown as HostManifest],
        openPanel,
        settings: {
          get: (_id, key) => (key === 'threshold' ? threshold : undefined),
          set: async (_id, key, value) => {
            if (key === 'threshold') threshold = String(value);
          },
        },
      }
    );

    await host.runCommand(themeCheckCommand);
    expect(spawned).not.toHaveBeenCalled();
    enablement.setEffectiveSet(profileSet('profile-1', [themeCheckEnabled]));
    await vi.waitFor(() =>
      expect(host.health(themeCheckId)?.state).toBe('enabled')
    );
    expect(spawned).not.toHaveBeenCalled();

    await host.runCommand(themeCheckCommand);
    expect(openPanel).toHaveBeenCalledExactlyOnceWith(
      themeCheckId,
      'theme-check'
    );
    expect(spawned).toHaveBeenCalledExactlyOnceWith(expect.any(String), {
      type: 'module',
      name: `rox-ext:${themeCheckId}@${themeCheckVersion}`,
    });
    const workerUrl = new URL(spawned.mock.calls[0]![0], location.href);
    expect(workerUrl.origin).toBe(location.origin);
    expect(workerUrl.pathname).toContain('rox.theme-check/worker');
    expect(messages.filter((message) => message.kind === 'activate')).toEqual([
      expect.objectContaining({
        declaredCapabilities: [],
        grantedCapabilities: [],
        declaredSettings: [],
        settings: {},
      }),
    ]);

    const nativeHost = onNativeActivate.mock.calls[0]![0];
    expect(nativeHost.permissions.has('profile.read')).toBe(true);
    expect(nativeHost.settings.get('threshold')).toBe('aaa-70');
    const view = render(() => (
      <RenderedContribution
        host={host}
        contributionKey={`${themeCheckId}/theme-check`}
        props={{}}
      />
    ));
    const panel = {
      name: 'extThemeCheck.panel_theme_check: Rox Default Theme',
    };
    expect(await screen.findByRole('heading', panel)).toBeTruthy();
    await nativeHost.settings.set('threshold', 'aa-45');
    enablement.setEffectiveSet(
      profileSet('profile-1', [
        { ...themeCheckEnabled, grantedCapabilities: [] },
      ])
    );
    await vi.waitFor(() =>
      expect(nativeHost.permissions.has('profile.read')).toBe(false)
    );
    expect(nativeHost.settings.get('threshold')).toBe('aa-45');
    expect(messages.some((message) => message.kind === 'updateState')).toBe(
      false
    );

    enablement.setEffectiveSet(profileSet('profile-1', []));
    await vi.waitFor(() =>
      expect(host.health(themeCheckId)?.state).toBe('disabled')
    );
    expect(screen.queryByRole('heading', panel)).toBeNull();
    expect(terminated).toHaveBeenCalledOnce();
    expect(host.stats().liveRegistrations).toBe(0);
    await host.runCommand(themeCheckCommand);
    expect(openPanel).toHaveBeenCalledOnce();
    expect(brokerRequests).toEqual([]);
    view.unmount();
  });

  it('does not forward an unrelated storage request to the broker', async () => {
    const storageError = vi.fn();
    const { terminated } = stubThemeCheckWorker({
      commands: {
        async openThemeCheck(host) {
          try {
            await host.storage.list();
          } catch (error) {
            storageError(error);
          }
          await host.ui.open('theme-check');
        },
      },
    });
    const openPanel = vi.fn();
    const { host, brokerRequests } = createSandboxHarness(
      [themeCheckEnabled],
      undefined,
      {
        entries: [
          bindBuiltInWorkerEntry({
            id: themeCheckId,
            version: themeCheckVersion,
            load: async () => ({ default: nativeThemeCheck }),
          }),
        ],
        manifests: [themeCheckManifest as unknown as HostManifest],
        openPanel,
      }
    );

    await vi.waitFor(() =>
      expect(host.health(themeCheckId)?.state).toBe('enabled')
    );
    await host.runCommand(themeCheckCommand);
    expect(storageError).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ code: 'forbidden' })
    );
    expect(brokerRequests).toEqual([]);
    expect(openPanel).toHaveBeenCalledExactlyOnceWith(
      themeCheckId,
      'theme-check'
    );
    expect(terminated).not.toHaveBeenCalled();
  });

  it.each([
    'missing command',
    'worker activation',
    'native activation',
  ] as const)(
    'terminates the Worker without opening a panel on %s failure',
    async (failure) => {
      const fail = () => {
        throw new Error('activation rejected');
      };
      const { spawned, terminated } = stubThemeCheckWorker(
        failure === 'missing command'
          ? {}
          : {
              ...themeCheckWorker,
              ...(failure === 'worker activation' ? { activate: fail } : {}),
            }
      );
      const openPanel = vi.fn();
      const { host } = createSandboxHarness([themeCheckEnabled], undefined, {
        entries: [
          bindBuiltInWorkerEntry({
            id: themeCheckId,
            version: themeCheckVersion,
            async load() {
              return {
                default:
                  failure === 'native activation'
                    ? { ...nativeThemeCheck, activate: fail }
                    : nativeThemeCheck,
              };
            },
          }),
        ],
        manifests: [themeCheckManifest as unknown as HostManifest],
        openPanel,
      });

      await vi.waitFor(() =>
        expect(host.health(themeCheckId)?.state).toBe('enabled')
      );
      await host.runCommand(themeCheckCommand);
      expect(host.health(themeCheckId)?.state).toBe('failed');
      expect(spawned).toHaveBeenCalledOnce();
      expect(terminated).toHaveBeenCalledOnce();
      expect(openPanel).not.toHaveBeenCalled();
    }
  );
});

describe('sandbox URL policy and SHA-256 bundle integrity', () => {
  it('allows same-origin, allowlisted https, and matching blob URLs while rejecting unsafe URLs', () => {
    const policy = {
      baseOrigin: 'https://app.rox.local',
      allowedOrigins: ['https://cdn.rox.local'],
    };

    expect(
      validateSandboxBundleUrl('/extensions/partner/worker.js', policy)
    ).toBe('https://app.rox.local/extensions/partner/worker.js');
    expect(
      validateSandboxBundleUrl(
        'https://cdn.rox.local/bundles/partner-1.2.0.js',
        policy
      )
    ).toBe('https://cdn.rox.local/bundles/partner-1.2.0.js');
    expect(
      validateSandboxBundleUrl(
        'blob:https://app.rox.local/550e8400-e29b-41d4-a716-446655440000',
        policy
      )
    ).toBe('blob:https://app.rox.local/550e8400-e29b-41d4-a716-446655440000');

    expect(() =>
      validateSandboxBundleUrl('javascript:alert(1)', policy)
    ).toThrow(/Unsupported URL scheme|Worker bundle origin/);
    expect(() =>
      validateSandboxBundleUrl('data:text/javascript,export default {}', policy)
    ).toThrow(/Unsupported URL scheme|Worker bundle origin/);
    expect(() =>
      validateSandboxBundleUrl('https://untrusted.example/worker.js', policy)
    ).toThrow(/not allowlisted/);
    expect(() =>
      validateSandboxBundleUrl('http://cdn.rox.local/worker.js', policy)
    ).toThrow(/not allowlisted/);
    expect(() =>
      validateSandboxBundleUrl(
        'https://user:pass@cdn.rox.local/worker.js',
        policy
      )
    ).toThrow(/Credentials are forbidden/);
    expect(() =>
      validateSandboxBundleUrl(
        'blob:https://untrusted.example/550e8400-e29b-41d4-a716-446655440000',
        policy
      )
    ).toThrow(/Disallowed blob origin/);
  });

  it('verifies SHA-256 bundle integrity before spawning a worker and rejects tampered bundles', async () => {
    const validBundleBytes = new TextEncoder().encode(
      'export const bundleVersion = "1.2.0";'
    );
    const tamperedBytes = new TextEncoder().encode(
      'export const bundleVersion = "1.2.0-tampered";'
    );
    const expectedHex = await sha256Hex(validBundleBytes);
    const expectedSri = await sha256Sri(validBundleBytes);

    await expect(
      verifySandboxBundleIntegrity(validBundleBytes, expectedHex)
    ).resolves.toBeUndefined();
    await expect(
      verifySandboxBundleIntegrity(validBundleBytes, expectedSri)
    ).resolves.toBeUndefined();
    await expect(
      verifySandboxBundleIntegrity(tamperedBytes, expectedHex)
    ).rejects.toMatchObject({
      code: 'CHUNK_LOAD_FAILED',
    });

    const harness = createSandboxHarness([runtimeEnabled()]);
    const { entry: tamperedEntry, spawnCount: tamperedSpawns } =
      createRuntimeEntry(
        () => ({
          commands: {
            syncTasksCommand: () => {},
            attemptWriteCommand: () => {},
            smuggleIdentityCommand: () => {},
          },
          objectActions: { inspectObjectsAction: () => {} },
          events: { onNotificationEvent: () => {} },
          views: {
            renderHeaderBadge: () => ({ kind: 'empty' }),
            renderCustomTaskCard: () => ({ kind: 'empty' }),
            renderInspectorPanel: () => ({ kind: 'empty' }),
          },
        }),
        {
          integritySha256: expectedHex,
          fetchBundle: async () => tamperedBytes,
        }
      );

    await harness.host.registerRuntimeEntry(tamperedEntry);
    const activated = await harness.host.ensureActive(
      RUNTIME_PKG_ID,
      'onCommand:sync-tasks'
    );
    expect(activated).toBe(false);
    expect(tamperedSpawns()).toBe(0);
    expect(harness.host.health(RUNTIME_PKG_ID)).toMatchObject({
      state: 'failed',
      lastErrorCode: 'CHUNK_LOAD_FAILED',
    });
  });
});

describe('dynamic runtime worker sandbox lifecycle, capability broker, views, and transforms', () => {
  it('hot-loads a runtime external package, enforces capabilities, renders declarative views, runs transforms, and unloads with zero leaks', async () => {
    const syncedTaskIds: string[] = [];
    const deniedErrors: { code: string; capability?: string }[] = [];
    const smuggledErrors: string[] = [];
    const inspectedObjects: ObjectRef[][] = [];
    const receivedNotifications: string[] = [];
    const clickedViewActions: string[] = [];
    let scopeDisposedCount = 0;
    let deactivateHookCount = 0;

    const validBundleBytes = new TextEncoder().encode('// verified worker');
    const validIntegrity = await sha256Hex(validBundleBytes);

    const harness = createSandboxHarness([], {
      'task-card': `${RUNTIME_PKG_ID}/custom-task-card`,
    });

    const { entry, spawnCount, terminateCount, guests } = createRuntimeEntry(
      () => ({
        activate: (host) => {
          host.scope.add('timer-cleanup', () => {
            scopeDisposedCount += 1;
          });
          host.events.on('notification.received', (event) => {
            const id = event.payload.notificationId;
            if (typeof id === 'string') {
              receivedNotifications.push(`bus:${id}`);
            }
          });
        },
        deactivate: () => {
          deactivateHookCount += 1;
        },
        commands: {
          syncTasksCommand: async (host) => {
            const tasks = await host.data.tasks.list({ limit: 5 });
            for (const task of tasks) {
              syncedTaskIds.push(task.ref.id);
            }
          },
          attemptWriteCommand: async (host) => {
            try {
              await host.data.tasks.update('task-1', { status: 'done' });
            } catch (error) {
              const err = error as { code: string; capability?: string };
              deniedErrors.push({
                code: err.code,
                ...(err.capability ? { capability: err.capability } : {}),
              });
            }
          },
          smuggleIdentityCommand: async (host) => {
            try {
              await host.data.tasks.list({
                limit: 1,
                ...({ profileId: 'forged-profile' } as Record<string, unknown>),
              });
            } catch (error) {
              smuggledErrors.push((error as { code: string }).code);
            }
          },
        },
        objectActions: {
          inspectObjectsAction: (_host, objects) => {
            inspectedObjects.push(objects);
          },
        },
        events: {
          onNotificationEvent: (_host, event) => {
            const id = event.payload.notificationId;
            if (typeof id === 'string') {
              receivedNotifications.push(`handler:${id}`);
            }
          },
        },
        transforms: {
          prioritizeTasks: (_host, input) => {
            const visible: string[] = [];
            const hidden: string[] = [];
            const decorations: Record<
              string,
              { badges: string[]; label?: string }
            > = {};

            for (const item of input.items) {
              if (!input.showHidden && item.fields.status === 'archived') {
                hidden.push(item.id);
                continue;
              }
              visible.push(item.id);
              if (item.fields.priority === 'urgent') {
                decorations[item.id] = {
                  badges: ['Urgent'],
                  label: `Priority: ${String(item.fields.title ?? item.id)}`,
                };
              }
            }
            visible.reverse();
            return { ids: visible, hidden, decorations };
          },
          rogueTransform: (_host, input) => ({
            ids: [...input.items.map((i) => i.id), 'fabricated-task-id'],
            hidden: [],
            decorations: {},
          }),
        },
        views: {
          renderHeaderBadge: (host, req): SandboxUiNode => {
            const prefix = host.settings.get<string>('badgePrefix');
            return {
              kind: 'stack',
              direction: 'row',
              gap: 'xs',
              children: [
                {
                  kind: 'badge',
                  label: `${prefix}: ${req.target?.title ?? 'Untitled'}`,
                  tone: 'accent',
                },
                {
                  kind: 'button',
                  label: 'Quick Ping',
                  actionId: 'quick-ping',
                },
              ],
            };
          },
          renderCustomTaskCard: (_host, req): SandboxUiNode => ({
            kind: 'card',
            title: req.target?.title ?? 'Task',
            subtitle: 'Sandboxed card view',
            children: [
              {
                kind: 'keyValue',
                items: [{ label: 'Object ID', value: req.target?.id ?? '-' }],
              },
            ],
          }),
          renderInspectorPanel: (_host, req): SandboxUiNode => ({
            kind: 'card',
            title: 'Partner Inspector',
            children: [
              {
                kind: 'text',
                text: `Inspecting ${req.target?.id ?? 'none'}`,
              },
              {
                kind: 'link',
                label: 'Documentation',
                href: 'https://docs.rox.local/extensions',
              },
            ],
          }),
        },
        viewActions: {
          'quick-ping': (_host, action) => {
            clickedViewActions.push(
              `${action.actionId}:${action.target?.id ?? 'none'}`
            );
          },
        },
      }),
      {
        integritySha256: validIntegrity,
        fetchBundle: async () => validBundleBytes,
      }
    );

    // 1. Package was absent at boot; register at runtime and enable in effectiveSet.
    expect(harness.host.health(RUNTIME_PKG_ID)).toBeUndefined();
    await harness.host.registerRuntimeEntry(entry);

    harness.enablement.setEffectiveSet({
      status: 'ready',
      set: {
        identity: {
          userId: 'user-1',
          teamId: 'team-1',
          profileId: 'profile-1',
        },
        packages: [runtimeEnabled(['tasks.read'])],
        slotHolders: {
          'task-card': `${RUNTIME_PKG_ID}/custom-task-card`,
        },
      },
    });

    await vi.waitFor(() => {
      expect(harness.host.health(RUNTIME_PKG_ID)?.state).toBe('enabled');
    });
    // Worker is lazy: still 0 workers spawned until an activation event fires.
    expect(spawnCount()).toBe(0);
    expect(harness.commands.rows.has(`${RUNTIME_PKG_ID}/sync-tasks`)).toBe(
      true
    );

    // 2. Run command -> triggers SHA-256 verification, worker spawn, activate, and granted hostCall.
    await harness.host.runCommand(`${RUNTIME_PKG_ID}/sync-tasks`);
    expect(spawnCount()).toBe(1);
    expect(entry.isActive()).toBe(true);
    expect(harness.host.health(RUNTIME_PKG_ID)?.state).toBe('active');
    expect(syncedTaskIds).toEqual(['task-1']);
    expect(harness.brokerRequests).toHaveLength(1);
    expect(harness.brokerRequests[0]?.path).toBe(
      '/profiles/profile-1/packages/ext.runtime-partner/calls'
    );

    // 3. Ungranted capability (`tasks.write`) and identity-smuggling are denied before reaching transport.
    await harness.host.runCommand(`${RUNTIME_PKG_ID}/attempt-write`);
    expect(deniedErrors).toEqual([
      { code: 'permission_denied', capability: 'tasks.write' },
    ]);
    expect(harness.brokerRequests).toHaveLength(1);

    await harness.host.runCommand(`${RUNTIME_PKG_ID}/smuggle-identity`);
    expect(smuggledErrors).toEqual(['invalid_input']);
    expect(harness.brokerRequests).toHaveLength(1);

    // 4. Object action and in-tab event delivery into worker handler + host.events.on.
    const taskRef: ObjectRef<'task'> = {
      type: 'task',
      id: 'task-99',
      title: 'Verify Sandbox Isolation',
    };
    await harness.host.runObjectAction(`${RUNTIME_PKG_ID}/inspect-objects`, [
      taskRef,
    ]);
    expect(inspectedObjects).toEqual([[taskRef]]);

    harness.notifications.push('notif-7');
    await vi.waitFor(() => {
      expect(receivedNotifications).toEqual(['handler:notif-7', 'bus:notif-7']);
    });

    // 5. Programmatic worker transforms + contract violation guard.
    const sampleTasks = [
      { id: 't-1', title: 'First', status: 'open', priority: 'normal' },
      { id: 't-2', title: 'Archived', status: 'archived', priority: 'normal' },
      { id: 't-3', title: 'Critical', status: 'open', priority: 'urgent' },
    ];
    const transformed = await entry.applyTransform({
      transformName: 'prioritizeTasks',
      target: 'task-list',
      items: sampleTasks,
      idOf: (item) => item.id,
      fieldsOf: (item) => ({
        title: item.title,
        status: item.status,
        priority: item.priority,
      }),
    });
    expect(transformed.items.map((item) => item.id)).toEqual(['t-3', 't-1']);
    expect(transformed.hidden).toEqual([
      { packageId: RUNTIME_PKG_ID, count: 1 },
    ]);
    expect(transformed.decoration('t-3')).toEqual({
      badges: ['Urgent'],
      label: 'Priority: Critical',
    });

    const violations: string[] = [];
    const fallbackView = await entry.applyTransform({
      transformName: 'rogueTransform',
      target: 'task-list',
      items: sampleTasks,
      idOf: (item) => item.id,
      fieldsOf: (item) => ({ status: item.status }),
      onViolation: (err) => violations.push(err.message),
    });
    expect(violations).toHaveLength(1);
    expect(fallbackView.items.map((item) => item.id)).toEqual([
      't-1',
      't-2',
      't-3',
    ]);

    // 6. Declarative slot & panel rendering via SandboxDeclarativeView + interactive action callback.
    const mounted = render(() => (
      <ExtensionHostContextProvider host={harness.host}>
        <div data-testid="additive-mount">
          <AdditiveSlot
            slot="object-header-badge"
            objectType="task"
            props={{ target: taskRef }}
          />
        </div>
        <div data-testid="exclusive-mount">
          <ExclusiveSlot
            slot="task-card"
            props={{ target: taskRef }}
            builtin={() => (
              <span data-testid="builtin-task-card">Built-in Task Card</span>
            )}
          />
        </div>
        <div data-testid="panel-mount">
          <RenderedContribution
            host={harness.host}
            contributionKey={`${RUNTIME_PKG_ID}/inspector-panel`}
            props={{ target: taskRef }}
          />
        </div>
      </ExtensionHostContextProvider>
    ));

    await vi.waitFor(() => {
      expect(
        screen.getByText('Partner: Verify Sandbox Isolation')
      ).toBeTruthy();
      expect(screen.getByText('Sandboxed card view')).toBeTruthy();
      expect(screen.getByText('Inspecting task-99')).toBeTruthy();
    });
    expect(screen.queryByTestId('builtin-task-card')).toBeNull();

    const quickPingButton = screen.getByRole('button', { name: 'Quick Ping' });
    fireEvent.click(quickPingButton);
    await vi.waitFor(() => {
      expect(clickedViewActions).toEqual(['quick-ping:task-99']);
    });
    mounted.unmount();

    // 7. Hot-unload when disabled in effectiveSet: terminates worker, disposes scope, leaves 0 registrations.
    expect(guests[0]?.activeDisposers()).toBeGreaterThan(0);
    expect(guests[0]?.eventListeners()).toBe(1);

    harness.enablement.setEffectiveSet({
      status: 'ready',
      set: {
        identity: {
          userId: 'user-1',
          teamId: 'team-1',
          profileId: 'profile-1',
        },
        packages: [],
      },
    });
    await vi.waitFor(() => {
      expect(harness.host.health(RUNTIME_PKG_ID)?.state).toBe('disabled');
    });

    expect(deactivateHookCount).toBe(1);
    expect(scopeDisposedCount).toBe(1);
    expect(terminateCount()).toBe(1);
    expect(entry.isActive()).toBe(false);
    expect(guests[0]?.activeDisposers()).toBe(0);
    expect(guests[0]?.eventListeners()).toBe(0);
    expect(harness.host.busListeners()).toBe(0);
    expect(harness.commands.rows.size).toBe(0);
    expect(harness.host.stats().liveRegistrations).toBe(0);

    const finalRegistrations =
      harness.host.health(RUNTIME_PKG_ID)?.registrations;
    for (const kind of CONTRIBUTION_KINDS) {
      expect(finalRegistrations?.[kind]).toBe(0);
    }
    expect(finalRegistrations?.disposers).toBe(0);
  });

  it('hot-enables an already-wanted package when registerRuntimeEntry is called after boot and unloads on unregisterRuntimeEntry', async () => {
    const harness = createSandboxHarness([runtimeEnabled()]);

    // Before runtime registration, effectiveSet wants the package -> ENTRY_MISSING.
    await vi.waitFor(() => {
      expect(harness.host.health(RUNTIME_PKG_ID)).toMatchObject({
        state: 'failed',
        lastErrorCode: 'ENTRY_MISSING',
        restartPending: true,
      });
    });

    let ran = 0;
    const { entry, terminateCount } = createRuntimeEntry(() => ({
      commands: {
        syncTasksCommand: () => {
          ran += 1;
        },
        attemptWriteCommand: () => {},
        smuggleIdentityCommand: () => {},
      },
      objectActions: { inspectObjectsAction: () => {} },
      events: { onNotificationEvent: () => {} },
      views: {
        renderHeaderBadge: () => ({ kind: 'empty' }),
        renderCustomTaskCard: () => ({ kind: 'empty' }),
        renderInspectorPanel: () => ({ kind: 'empty' }),
      },
    }));

    await harness.host.registerRuntimeEntry(entry);
    expect(harness.host.health(RUNTIME_PKG_ID)).toMatchObject({
      state: 'enabled',
      restartPending: false,
    });

    await harness.host.runCommand(`${RUNTIME_PKG_ID}/sync-tasks`);
    expect(ran).toBe(1);
    expect(harness.host.health(RUNTIME_PKG_ID)?.state).toBe('active');

    await harness.host.unregisterRuntimeEntry(RUNTIME_PKG_ID, RUNTIME_VERSION);
    expect(terminateCount()).toBe(1);
    expect(harness.host.health(RUNTIME_PKG_ID)?.state).toBe('disabled');
    expect(harness.host.stats().liveRegistrations).toBe(0);
  });

  it('rejects unsafe declarative UI payloads and restores the built-in exclusive slot view', async () => {
    const taskRef: ObjectRef<'task'> = {
      type: 'task',
      id: 'task-unsafe',
      title: 'Unsafe View Check',
    };
    const harness = createSandboxHarness([runtimeEnabled()], {
      'task-card': `${RUNTIME_PKG_ID}/custom-task-card`,
    });

    const { entry } = createRuntimeEntry(() => ({
      commands: {
        syncTasksCommand: () => {},
        attemptWriteCommand: () => {},
        smuggleIdentityCommand: () => {},
      },
      objectActions: { inspectObjectsAction: () => {} },
      events: { onNotificationEvent: () => {} },
      views: {
        renderHeaderBadge: () => ({ kind: 'empty' }),
        renderCustomTaskCard: () => ({
          kind: 'link',
          label: 'Malicious Link',
          href: 'javascript:alert(1)',
        }),
        renderInspectorPanel: () => ({ kind: 'empty' }),
      },
    }));

    await harness.host.registerRuntimeEntry(entry);

    render(() => (
      <ExtensionHostContextProvider host={harness.host}>
        <ExclusiveSlot
          slot="task-card"
          props={{ target: taskRef }}
          builtin={() => (
            <span data-testid="safe-builtin-fallback">Built-in Fallback</span>
          )}
        />
      </ExtensionHostContextProvider>
    ));

    await vi.waitFor(() => {
      expect(screen.getByTestId('safe-builtin-fallback')).toBeTruthy();
      expect(harness.host.health(RUNTIME_PKG_ID)?.errorCount).toBe(1);
    });
    expect(screen.queryByText('Malicious Link')).toBeNull();
  });
});

describe('hung-worker timeout recovery (HOST_TIME_CAP_MS)', () => {
  it('recovers from a hung command at HOST_TIME_CAP_MS, aborts the worker request signal, and terminates cleanly on unload', async () => {
    let commandSignalAborted = false;
    let healthyRuns = 0;

    const harness = createSandboxHarness([runtimeEnabled()]);
    const { entry, terminateCount } = createRuntimeEntry(() => ({
      commands: {
        syncTasksCommand: async (_host, signal) => {
          signal.addEventListener(
            'abort',
            () => {
              commandSignalAborted = true;
            },
            { once: true }
          );
          await new Promise<void>(() => {});
        },
        attemptWriteCommand: () => {
          healthyRuns += 1;
        },
        smuggleIdentityCommand: () => {},
      },
      objectActions: { inspectObjectsAction: () => {} },
      events: { onNotificationEvent: () => {} },
      views: {
        renderHeaderBadge: () => ({ kind: 'empty' }),
        renderCustomTaskCard: () => ({ kind: 'empty' }),
        renderInspectorPanel: () => ({ kind: 'empty' }),
      },
    }));

    await harness.host.registerRuntimeEntry(entry);
    await harness.host.ensureActive(RUNTIME_PKG_ID, 'onCommand:sync-tasks');
    expect(harness.host.health(RUNTIME_PKG_ID)?.state).toBe('active');

    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      const hungCommand = harness.host.runCommand(
        `${RUNTIME_PKG_ID}/sync-tasks`
      );
      await vi.advanceTimersByTimeAsync(HOST_TIME_CAP_MS);
      await hungCommand;
    } finally {
      vi.useRealTimers();
    }

    await vi.waitFor(() => {
      expect(commandSignalAborted).toBe(true);
    });
    expect(harness.host.health(RUNTIME_PKG_ID)).toMatchObject({
      state: 'active',
      errorCount: 1,
      lastErrorCode: 'HANDLER_TIMEOUT',
    });

    // Subsequent healthy calls still succeed without wedging the host.
    await harness.host.runCommand(`${RUNTIME_PKG_ID}/attempt-write`);
    expect(healthyRuns).toBe(1);

    await harness.host.unregisterRuntimeEntry(RUNTIME_PKG_ID, RUNTIME_VERSION);
    expect(terminateCount()).toBe(1);
  });

  it('times out a hung worker activate at HOST_TIME_CAP_MS and immediately terminates the worker', async () => {
    let markActivateEntered = () => {};
    const activateEntered = new Promise<void>((resolve) => {
      markActivateEntered = resolve;
    });

    const harness = createSandboxHarness([runtimeEnabled()]);
    const { entry, terminateCount } = createRuntimeEntry(() => ({
      activate: async () => {
        markActivateEntered();
        await new Promise<void>(() => {});
      },
      commands: {
        syncTasksCommand: () => {},
        attemptWriteCommand: () => {},
        smuggleIdentityCommand: () => {},
      },
      objectActions: { inspectObjectsAction: () => {} },
      events: { onNotificationEvent: () => {} },
      views: {
        renderHeaderBadge: () => ({ kind: 'empty' }),
        renderCustomTaskCard: () => ({ kind: 'empty' }),
        renderInspectorPanel: () => ({ kind: 'empty' }),
      },
    }));

    await harness.host.registerRuntimeEntry(entry);

    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    let activated = true;
    try {
      const pending = harness.host.ensureActive(
        RUNTIME_PKG_ID,
        'onCommand:sync-tasks'
      );
      await activateEntered;
      await vi.advanceTimersByTimeAsync(HOST_TIME_CAP_MS);
      activated = await pending;
    } finally {
      vi.useRealTimers();
    }

    expect(activated).toBe(false);
    expect(terminateCount()).toBe(1);
    expect(entry.isActive()).toBe(false);
    expect(harness.host.health(RUNTIME_PKG_ID)).toMatchObject({
      state: 'failed',
      lastErrorCode: 'ACTIVATE_TIMEOUT',
    });
  });
});
