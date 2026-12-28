import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { EnabledPackage, HostManifest } from '../core/types';
import { EXTENSION_ENTRIES } from '../entries.generated';
import { EXTENSION_MANIFESTS } from '../manifests.generated';
import type { BrokerRequest } from '../primitives/broker';
import { createExtensionHost } from '../primitives/host';
import {
  createFakeCommands,
  createFakeEnablement,
  createFakeNotifications,
} from '../tests/control-package';
import {
  followTestBundle,
  TEST_BUNDLE_ID,
  type TestBundleSource,
} from './test-bundle';
import type { SandboxTransportFactory } from './worker-adapter';

const FIXTURE = path.resolve(
  __dirname,
  '../../../../../../extensions/testdata/rox.test-bundle/package'
);
const workerSource = readFileSync(path.join(FIXTURE, 'worker.js'), 'utf8');
const manifest: HostManifest = JSON.parse(
  readFileSync(path.join(FIXTURE, 'rox-extension.json'), 'utf8')
);
const COMMAND = `${TEST_BUNDLE_ID}/bundle-ping`;

const sha256 = (text: string) =>
  createHash('sha256').update(text).digest('hex');

const bundle = (source = workerSource): TestBundleSource => ({
  manifest,
  workerSource: source,
  workerSha256: sha256(workerSource),
});

const enabled = (
  grantedCapabilities: EnabledPackage['grantedCapabilities'] = ['tasks.read']
): EnabledPackage => ({
  id: TEST_BUNDLE_ID,
  version: manifest.version,
  installId: 'install-test-bundle',
  grantedCapabilities,
});

const setOf = (packages: EnabledPackage[]) => ({
  status: 'ready' as const,
  set: {
    identity: { userId: 'user-1', teamId: 'team-1', profileId: 'profile-1' },
    packages,
  },
});

/** Runs the served worker source in its own context, as a browser Worker would. */
function createSourceTransport() {
  const live = new Set<object>();
  const spawned = vi.fn();
  const factory: SandboxTransportFactory = ({ verifiedBytes }) => {
    const worker = {};
    live.add(worker);
    spawned();
    const toWorker = new Set<(event: { data: unknown }) => void>();
    const toHost = new Set<(message: unknown) => void>();
    const deliver = (listeners: Iterable<() => void>) =>
      queueMicrotask(() => {
        if (!live.has(worker)) return;
        for (const listener of listeners) listener();
      });
    vm.runInNewContext(new TextDecoder().decode(verifiedBytes), {
      self: {
        addEventListener: (
          _type: string,
          listener: (event: { data: unknown }) => void
        ) => toWorker.add(listener),
        postMessage: (message: unknown) => {
          const data = structuredClone(message);
          deliver([...toHost].map((listener) => () => listener(data)));
        },
      },
    });
    return {
      postMessage: (message) => {
        const data = structuredClone(message);
        deliver([...toWorker].map((listener) => () => listener({ data })));
      },
      onMessage: (listener) => {
        toHost.add(listener);
        return () => toHost.delete(listener);
      },
      terminate: () => live.delete(worker),
    };
  };
  return { factory, spawned, live: () => live.size };
}

const running: (() => Promise<void>)[] = [];

afterEach(async () => {
  for (const stop of running.splice(0)) await stop();
});

function start(options: {
  packages: EnabledPackage[];
  read?: (version: string, signal: AbortSignal) => Promise<TestBundleSource>;
}) {
  const enablement = createFakeEnablement(setOf(options.packages));
  const requests: BrokerRequest[] = [];
  const toast = vi.fn();
  const reportError = vi.fn();
  const transport = createSourceTransport();
  const read = vi.fn(options.read ?? (async () => bundle()));
  const { host, dispose } = createRoot((dispose) => {
    const host = createExtensionHost({
      enablement: enablement.source,
      entries: [],
      manifests: [],
      platform: 'web',
      commands: createFakeCommands().sink,
      translate: (_namespace, key, params) =>
        `${key} ${JSON.stringify(params ?? {})}`,
      notifications: createFakeNotifications().feed,
      transport: {
        send: async (request) => {
          requests.push(request);
          return { status: 200, body: { value: [] } };
        },
      },
      surfacesEnabled: () => true,
      toast,
    });
    followTestBundle({
      host,
      effectiveSet: enablement.source.effectiveSet,
      read,
      reportError,
      transportFactory: transport.factory,
    });
    return { host, dispose };
  });
  running.push(async () => {
    await host.dispose();
    dispose();
  });
  return { host, enablement, requests, toast, reportError, transport, read };
}

const isEnabled = (host: ReturnType<typeof start>['host']) =>
  host.registries
    .rows('command')
    .some((row) => row.packageId === TEST_BUNDLE_ID);

describe('signed test bundle', () => {
  it('is absent from the build', () => {
    expect(EXTENSION_ENTRIES.some((e) => e.id === TEST_BUNDLE_ID)).toBe(false);
    expect(EXTENSION_MANIFESTS.some((m) => m.id === TEST_BUNDLE_ID)).toBe(
      false
    );
  });

  it('is enabled, used and removed as the effective set changes', async () => {
    const t = start({ packages: [] });
    expect(t.read).not.toHaveBeenCalled();

    t.enablement.setEffectiveSet(setOf([enabled()]));
    await vi.waitFor(() => expect(isEnabled(t.host)).toBe(true));
    expect(t.transport.live()).toBe(0);

    await t.host.runCommand(COMMAND);
    expect(t.requests).toHaveLength(1);
    expect(t.toast).toHaveBeenCalledWith(
      'toast_ping_done {"marker":"bundle-1","count":0}'
    );
    expect(t.transport.live()).toBe(1);

    t.enablement.setEffectiveSet({ status: 'pending' });
    expect(t.transport.live()).toBe(1);

    t.enablement.setEffectiveSet(setOf([]));
    await vi.waitFor(() => expect(t.transport.live()).toBe(0));
    expect(isEnabled(t.host)).toBe(false);
    expect(t.host.stats().liveRegistrations).toBe(0);
    expect(t.reportError).not.toHaveBeenCalled();
  });

  it('does not run without the consented capability', async () => {
    const t = start({ packages: [enabled([])] });
    await vi.waitFor(() =>
      expect(t.host.health(TEST_BUNDLE_ID)?.lastErrorCode).toBe(
        'PERMISSION_DENIED'
      )
    );
    expect(isEnabled(t.host)).toBe(false);
    expect(t.transport.spawned).not.toHaveBeenCalled();
  });

  it('refuses a host call outside the granted capabilities', async () => {
    const source = workerSource.replace('tasks.list', 'documents.read');
    expect(source).not.toBe(workerSource);
    const t = start({
      packages: [enabled()],
      read: async () => ({ ...bundle(source), workerSha256: sha256(source) }),
    });
    await vi.waitFor(() => expect(isEnabled(t.host)).toBe(true));
    await t.host.runCommand(COMMAND).catch(() => undefined);
    expect(t.transport.spawned).toHaveBeenCalledOnce();
    expect(t.requests).toHaveLength(0);
    expect(t.toast).not.toHaveBeenCalledWith(
      expect.stringContaining('toast_ping_done')
    );
  });

  it('reports nothing for a command the host gave up on', async () => {
    const { factory } = createSourceTransport();
    const worker = await factory({
      verifiedBytes: new TextEncoder().encode(workerSource),
    } as Parameters<SandboxTransportFactory>[0]);
    const sent: { kind: string; method?: string; callId?: string }[] = [];
    worker.onMessage((message) => sent.push(message as (typeof sent)[number]));
    const calls = () => sent.filter((message) => message.kind === 'hostCall');
    const channel = 'rox.extension-sandbox.v1' as const;
    const run = (requestId: string) =>
      worker.postMessage({
        channel,
        kind: 'runCommand',
        requestId,
        handlerName: 'runBundlePing',
      } as Parameters<typeof worker.postMessage>[0]);
    const answer = (callId = '') =>
      worker.postMessage({
        channel,
        kind: 'hostCallResult',
        callId,
        ok: true,
        value: [],
      });

    run('late');
    await vi.waitFor(() => expect(calls()).toHaveLength(1));
    worker.postMessage({
      channel,
      kind: 'abortCall',
      targetRequestId: 'late',
    });
    answer(calls()[0].callId);
    await vi.waitFor(() =>
      expect(sent.some((message) => message.kind === 'response')).toBe(true)
    );
    expect(calls().map((call) => call.method)).toEqual(['tasks.list']);

    run('next');
    await vi.waitFor(() => expect(calls()).toHaveLength(2));
    answer(calls()[1].callId);
    await vi.waitFor(() => expect(calls()[2]?.method).toBe('toast'));
  });

  it('does not start a worker whose source differs from its digest', async () => {
    const t = start({
      packages: [enabled()],
      read: async () => bundle(`${workerSource}\n// changed`),
    });
    await vi.waitFor(() => expect(isEnabled(t.host)).toBe(true));
    await t.host.runCommand(COMMAND).catch(() => undefined);
    expect(t.transport.spawned).not.toHaveBeenCalled();
    expect(t.requests).toHaveLength(0);
  });

  it('registers nothing when removed while the bundle is still loading', async () => {
    let answer = (_bundle: TestBundleSource) => {};
    let aborted: AbortSignal | undefined;
    const t = start({
      packages: [enabled()],
      read: (_version, signal) => {
        aborted = signal;
        return new Promise((resolve) => {
          answer = resolve;
        });
      },
    });
    await vi.waitFor(() => expect(t.read).toHaveBeenCalledOnce());
    t.enablement.setEffectiveSet(setOf([]));
    expect(aborted?.aborted).toBe(true);
    const register = vi.spyOn(t.host, 'registerRuntimeEntry');
    const answered = t.read.mock.results[0]?.value;
    answer(bundle());
    await answered;
    expect(register).not.toHaveBeenCalled();
    expect(isEnabled(t.host)).toBe(false);
    expect(t.transport.spawned).not.toHaveBeenCalled();
  });

  it('reports a bundle the server refuses', async () => {
    const failure = new Error('unknown_package');
    const t = start({
      packages: [enabled()],
      read: () => Promise.reject(failure),
    });
    await vi.waitFor(() => expect(t.reportError).toHaveBeenCalledWith(failure));
    expect(isEnabled(t.host)).toBe(false);
  });
});
