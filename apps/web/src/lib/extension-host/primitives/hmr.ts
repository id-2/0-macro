/**
 * Safe dev-mode HMR binding for extension modules, wired to a `DisposalScope`
 * and `ExtensionHost.registerRuntimeEntry` / `unregisterRuntimeEntry`.
 *
 * Phase 3 glue call site in `apps/web/src/lib/extension-host/extension-host.tsx`:
 *   const hmr = createExtensionHmrController(host);
 *   onCleanup(() => hmr.dispose());
 *   // For dev-loaded modules: hmr.attach({ id, version, hot: import.meta.hot, ... });
 */
import { fireAndForget } from '@core/util/fireAndForget';
import type { ExtensionModule } from '@rox-one/extension-sdk';
import {
  createDisposalScope,
  type DisposalScope,
  type Disposer,
} from '../core/disposal-scope';
import type {
  HostManifest,
  PackageId,
  RuntimeExtensionEntry,
} from '../core/types';
import type { ExtensionHost } from './host';

export type ExtensionHmrHostPort = Pick<
  ExtensionHost,
  'registerRuntimeEntry' | 'unregisterRuntimeEntry'
>;

/** Minimal subset of Vite's `import.meta.hot` interface. */
export type ExtensionHmrHot = {
  accept(callback: (mod: unknown) => void): void;
  dispose?(callback: () => void): void;
};

export type AttachExtensionHmrOptions = {
  readonly host: ExtensionHmrHostPort;
  readonly scope: Pick<DisposalScope, 'add' | 'disposed'>;
  readonly id: PackageId;
  readonly version: string;
  readonly manifest?: HostManifest;
  readonly hot?: ExtensionHmrHot;
  readonly toEntry?: (mod: unknown) => RuntimeExtensionEntry | undefined;
  readonly onReload?: (id: PackageId, version: string) => void;
  readonly onError?: (error: unknown, id: PackageId) => void;
};

function isExtensionModule(value: unknown): value is ExtensionModule {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as { handlers?: unknown }).handlers === 'object' &&
    (value as { handlers?: unknown }).handlers !== null
  );
}

function defaultModuleToEntry(
  mod: unknown,
  id: PackageId,
  version: string,
  manifest?: HostManifest
): RuntimeExtensionEntry | undefined {
  if (typeof mod !== 'object' || mod === null) return undefined;
  const candidate =
    'default' in mod ? (mod as { default?: unknown }).default : mod;
  if (!isExtensionModule(candidate)) return undefined;
  return {
    id,
    version,
    ...(manifest ? { manifest } : {}),
    load: async () => ({ default: candidate }),
  };
}

/**
 * Attaches a serialized HMR reload handler for one extension package to the
 * supplied disposal scope. No-ops cleanly outside dev HMR environments.
 */
export function attachExtensionHmr(
  options: AttachExtensionHmrOptions
): Disposer {
  if (!options.hot || options.scope.disposed()) {
    return () => {};
  }

  let active = true;
  let queue: Promise<void> = Promise.resolve();

  const enqueue = (task: () => Promise<void>) => {
    queue = queue.then(task).catch((error) => {
      options.onError?.(error, options.id);
    });
    fireAndForget(queue, 'extension-host');
  };

  const unregister = () => {
    enqueue(async () => {
      await options.host.unregisterRuntimeEntry(options.id, options.version);
    });
  };

  const detach = options.scope.add(
    `hmr:${options.id}@${options.version}`,
    () => {
      if (!active) return;
      active = false;
      unregister();
    }
  );

  options.hot.accept((nextModule) => {
    if (!active || options.scope.disposed()) return;
    const entry = options.toEntry
      ? options.toEntry(nextModule)
      : defaultModuleToEntry(
          nextModule,
          options.id,
          options.version,
          options.manifest
        );
    if (!entry) {
      options.onError?.(
        new Error(`HMR update for ${options.id} did not export an extension`),
        options.id
      );
      return;
    }
    enqueue(async () => {
      if (!active || options.scope.disposed()) return;
      await options.host.registerRuntimeEntry(entry);
      if (active && !options.scope.disposed()) {
        options.onReload?.(entry.id, entry.version);
      }
    });
  });

  options.hot.dispose?.(() => {
    if (!active || options.scope.disposed()) return;
    unregister();
  });

  return detach;
}

export type ExtensionHmrController = {
  attach(options: Omit<AttachExtensionHmrOptions, 'host' | 'scope'>): Disposer;
  size(): number;
  dispose(): void;
};

/**
 * Owns a single `DisposalScope` across all dev HMR extension bindings tied to
 * one `ExtensionHost` instance.
 */
export function createExtensionHmrController(
  host: ExtensionHmrHostPort
): ExtensionHmrController {
  const scope = createDisposalScope();
  return {
    attach: (options) =>
      attachExtensionHmr({
        ...options,
        host,
        scope,
      }),
    size: () => scope.size(),
    dispose: () => {
      scope.dispose();
    },
  };
}
