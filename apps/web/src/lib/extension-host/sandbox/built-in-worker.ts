import type { CommandHandler, Host } from '@rox-one/extension-sdk';
import type { ExtensionEntry, HostManifest } from '../core/types';
import { HostCallError } from '../primitives/host-call-error';

function deny(): never {
  throw new HostCallError('forbidden');
}

const noSubscription = () => () => {};

/** The Worker may open only the native Theme Check panel. */
function commandHost(host: Host): Host {
  return {
    context: host.context,
    ui: {
      async open(panel, target) {
        if (panel !== 'theme-check' || target !== undefined) deny();
        await host.ui.open(panel);
      },
      openBeside: deny,
      t: deny,
      toast: deny,
    },
    permissions: { has: () => false, onChange: noSubscription },
    settings: { get: deny, set: deny, onChange: noSubscription },
    get data() {
      return deny();
    },
    get storage() {
      return deny();
    },
    get log() {
      return deny();
    },
  };
}

/** Called only on the generated app registry, not on catalog entries. */
export function bindBuiltInWorkerEntry(entry: ExtensionEntry): ExtensionEntry {
  if (entry.id !== 'rox.theme-check' || entry.version !== '0.1.3') return entry;

  return {
    id: entry.id,
    version: entry.version,
    async load(options) {
      // Keep native and Worker code behind the registry's lazy-load boundary.
      const [
        { default: native },
        { default: manifest },
        { default: bundleUrl },
        { createWorkerExtensionEntry },
      ] = await Promise.all([
        entry.load(options),
        import('@app/extensions/rox.theme-check/rox-extension.json'),
        import('@app/extensions/rox.theme-check/worker?worker&url'),
        import('./worker-adapter'),
      ]);
      const bundledManifest = manifest as unknown as HostManifest;
      const { default: worker } = await createWorkerExtensionEntry({
        id: entry.id,
        version: entry.version,
        bundleUrl,
        manifest: {
          ...bundledManifest,
          contributions: bundledManifest.contributions.filter(
            (contribution) =>
              contribution.kind === 'command' &&
              contribution.id === 'open-theme-check'
          ),
          permissions: [],
          settings: [],
        },
      }).load(options);
      const run = worker.handlers.openThemeCheck as CommandHandler | undefined;
      if (!run) {
        throw new Error(
          'The bundled Theme Check Worker did not register its command'
        );
      }

      let guestHost: Host;
      return {
        default: {
          ...native,
          handlers: {
            ...native.handlers,
            openThemeCheck: () => run(guestHost),
          },
          async activate(host) {
            guestHost = commandHost(host);
            await worker.activate?.(guestHost);
            await native.activate?.(host);
          },
          async deactivate(host) {
            try {
              await worker.deactivate?.(guestHost);
            } finally {
              await native.deactivate?.(host);
            }
          },
        },
      };
    },
  };
}
