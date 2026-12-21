import type {
  ExtensionEntry,
  ExtensionModule,
  HostManifest,
} from '../core/types';

type LoadBoundEntry = (
  entry: ExtensionEntry,
  options?: { signal?: AbortSignal }
) => Promise<{ default: ExtensionModule }>;

/** Load this registry binding lazily. The command uses RPC; panels stay native. */
const loadThemeCheck: LoadBoundEntry = async (entry, options) => {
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
  const { default: worker } = await createWorkerExtensionEntry({
    id: entry.id,
    version: entry.version,
    manifest: manifest as unknown as HostManifest,
    bundleUrl,
  }).load(options);
  const openThemeCheck = worker.handlers.openThemeCheck;
  if (!openThemeCheck) {
    throw new Error(
      'The bundled Theme Check Worker did not register its command'
    );
  }

  return {
    default: {
      ...native,
      handlers: {
        ...native.handlers,
        openThemeCheck,
      },
      async activate(host) {
        await worker.activate?.(host);
        await native.activate?.(host);
      },
      async deactivate(host) {
        try {
          await worker.deactivate?.(host);
        } finally {
          await native.deactivate?.(host);
        }
      },
    },
  };
};

/** Only called for the generated app entries, never for catalog descriptions. */
export function bindBuiltInWorkerEntry(
  entry: ExtensionEntry,
  loadBound: LoadBoundEntry = loadThemeCheck
): ExtensionEntry {
  if (entry.id !== 'rox.theme-check' || entry.version !== '0.1.3') return entry;
  return {
    id: entry.id,
    version: entry.version,
    load: (options) => loadBound(entry, options),
  };
}
