/**
 * Runs the signed test bundle, the one package whose code this build does not
 * contain. The server serves it only from a catalog signed in the `test`
 * domain, which it accepts in the local environment alone, and only to a person
 * who has it enabled. Install, consent, enable and removal are the server's;
 * this module turns the bundle in the effective set into a sandboxed worker
 * entry and drops the entry when the bundle leaves the set.
 */
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type Accessor,
  createEffect,
  createMemo,
  on,
  onCleanup,
} from 'solid-js';
import type { EffectiveSetState } from '../context/contracts';
import type { HostManifest } from '../core/types';
import type { ExtensionHost } from '../primitives/host';
import {
  createWorkerExtensionEntry,
  type SandboxTransportFactory,
} from './worker-adapter';

export const TEST_BUNDLE_ID = 'rox.test-bundle';

export type TestBundleSource = {
  readonly manifest: HostManifest;
  readonly workerSource: string;
  readonly workerSha256: string;
};

export type FollowTestBundleOptions = {
  readonly host: Pick<
    ExtensionHost,
    'registerRuntimeEntry' | 'unregisterRuntimeEntry'
  >;
  readonly effectiveSet: Accessor<EffectiveSetState>;
  readonly read: (
    version: string,
    signal: AbortSignal
  ) => Promise<TestBundleSource>;
  readonly reportError: (error: unknown) => void;
  /** Tests run the worker source without a browser Worker. */
  readonly transportFactory?: SandboxTransportFactory;
};

export function followTestBundle(options: FollowTestBundleOptions): void {
  const { host } = options;
  // A refetch that is pending or failed changes nothing, as in the host.
  const enabledVersion = createMemo<string | undefined>((previous) => {
    const state = options.effectiveSet();
    if (state.status !== 'ready') return previous;
    return state.set.packages.find((pkg) => pkg.id === TEST_BUNDLE_ID)?.version;
  });

  const register = async (version: string, signal: AbortSignal) => {
    try {
      const bundle = await options.read(version, signal);
      if (signal.aborted) return;
      const { workerSource, workerSha256, manifest } = bundle;
      await host.registerRuntimeEntry(
        createWorkerExtensionEntry({
          id: TEST_BUNDLE_ID,
          version,
          manifest,
          bundleUrl: `/extensions/test-bundles/${TEST_BUNDLE_ID}/${version}/worker.js`,
          integritySha256: workerSha256,
          fetchBundle: async () => new TextEncoder().encode(workerSource),
          transportFactory: options.transportFactory,
        })
      );
    } catch (error) {
      if (!signal.aborted) options.reportError(error);
    }
  };

  createEffect(
    on(enabledVersion, (version) => {
      if (version === undefined) return;
      const controller = new AbortController();
      fireAndForget(register(version, controller.signal), 'extension-host');
      onCleanup(() => {
        controller.abort();
        fireAndForget(
          host.unregisterRuntimeEntry(TEST_BUNDLE_ID, version),
          'extension-host'
        );
      });
    })
  );
}
