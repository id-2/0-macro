import type {
  CommandRow,
  EffectiveSetState,
} from '@app/lib/extension-host/context/contracts';
import { createExtensionHost } from '@app/lib/extension-host/primitives/host';
import {
  followTestBundle,
  TEST_BUNDLE_ID,
  type TestBundleSource,
} from '@app/lib/extension-host/sandbox/test-bundle';
import { createSignal, For } from 'solid-js';
import { render } from 'solid-js/web';

const VERSION = '0.1.0';

const setOf = (enabled: boolean): EffectiveSetState => ({
  status: 'ready',
  set: {
    identity: { userId: 'user-1', teamId: 'team-1', profileId: 'profile-1' },
    packages: enabled
      ? [
          {
            id: TEST_BUNDLE_ID,
            version: VERSION,
            installId: 'install-1',
            grantedCapabilities: ['tasks.read'],
          },
        ]
      : [],
  },
});

/** The host with the page's real Worker; the bundle and the task list are HTTP. */
function ExtensionTestBundleFixture() {
  const [effectiveSet, setEffectiveSet] = createSignal(setOf(false));
  const [commands, setCommands] = createSignal<readonly CommandRow[]>([]);
  const [toasts, setToasts] = createSignal<string[]>([]);
  const [errors, setErrors] = createSignal<string[]>([]);
  const fail = (error: unknown) =>
    setErrors((rows) => [...rows, String(error)]);

  const host = createExtensionHost({
    enablement: { effectiveSet },
    entries: [],
    manifests: [],
    platform: 'web',
    commands: {
      register(row) {
        setCommands((rows) => [...rows, row]);
        return () => setCommands((rows) => rows.filter((r) => r !== row));
      },
    },
    translate: (_namespace, key, params) =>
      `${key} ${JSON.stringify(params ?? {})}`,
    notifications: { subscribe: () => () => {} },
    transport: {
      send: async () => {
        const response = await fetch('/broker');
        return { status: response.status, body: await response.json() };
      },
    },
    surfacesEnabled: () => true,
    toast: (text) => setToasts((rows) => [...rows, text]),
  });
  followTestBundle({
    host,
    effectiveSet,
    read: async (version, signal): Promise<TestBundleSource> => {
      const response = await fetch(`/test-bundle/${version}`, { signal });
      return response.json();
    },
    reportError: fail,
  });

  return (
    <main>
      <button type="button" onClick={() => setEffectiveSet(setOf(true))}>
        Enable
      </button>
      <button type="button" onClick={() => setEffectiveSet(setOf(false))}>
        Remove
      </button>
      <For each={commands()}>
        {(row) => (
          <button
            type="button"
            onClick={() =>
              host.runCommand(`${TEST_BUNDLE_ID}/bundle-ping`).catch(fail)
            }
          >
            {row.title()}
          </button>
        )}
      </For>
      <output data-testid="toasts">{toasts().join('\n')}</output>
      <output data-testid="health">
        {host.health(TEST_BUNDLE_ID)?.lastErrorCode}
      </output>
      <output data-testid="errors">{errors().join('\n')}</output>
    </main>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
render(() => <ExtensionTestBundleFixture />, root);
