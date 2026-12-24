/**
 * Builds the SDK `Host` a package receives in `activate`, `deactivate` and
 * every handler. The host establishes the identity; request parameters never
 * replace it. Data and storage go through the web broker (`./broker`), which
 * checks the manifest and the grants before a request leaves the tab; without
 * a transport every such call rejects with `host_unavailable`.
 */
import type {
  ActivationContext,
  Capability,
  Host,
  HostData,
  HostDocuments,
  HostTasks,
  ObjectRef,
  Settings,
  SettingValue,
  Storage,
} from '@rox-one/extension-sdk';
import type { Disposer } from '../core/disposal-scope';
import type { HostManifest } from '../core/types';
import {
  authorize,
  authorizeLocal,
  type BrokerScope,
  type BrokerTransport,
  createPackageBroker,
  hasCapability,
  type PackagePolicy,
  saveBrokeredSetting,
} from './broker';
import { HostCallError } from './host-call-error';

export { HostCallError } from './host-call-error';

/**
 * Opens `target` in a split next to the pane of `beside`. `signal` is the
 * package's activation signal: an opener that awaits must not open once it aborts.
 */
export type SplitOpener = (
  target: ObjectRef,
  beside: ObjectRef,
  signal: AbortSignal
) => void | Promise<void>;

/**
 * Creates a document of `fileType` holding `bytes`, as the person: the app's
 * upload path. `signal` is the package's activation signal.
 */
export type DocumentCreator = (
  request: { name: string; fileType: string; bytes: Uint8Array },
  signal: AbortSignal
) => Promise<ObjectRef<'document'>>;

export type PackageHostInput = {
  manifest: Pick<HostManifest, 'id' | 'version' | 'permissions' | 'settings'>;
  packagePolicy?: PackagePolicy;
  installId: string;
  profileId: string;
  locale: string;
  signal: AbortSignal;
  /** Grants of the effective set now; read on every call. */
  granted: () => readonly Capability[];
  translate: (key: string, params?: Record<string, string | number>) => string;
  open: (contributionId: string, target?: ObjectRef) => Promise<void>;
  openBeside?: SplitOpener;
  /** `Host.documents.create` (host feature `documentCreate`). */
  createDocument?: DocumentCreator;
  /** The file types the package's `documentProvider`s declare with `create`. */
  createsFileTypes?: readonly string[];
  toast?: (text: string) => void;
  log?: (
    level: 'info' | 'warn' | 'error',
    code: string,
    fields?: Record<string, string | number | boolean>
  ) => void;
  transport?: BrokerTransport;
  /** The stored value of a declared setting of this install, if any. */
  storedSetting?: (key: string) => SettingValue | undefined;
  /** Optional custom settings writer; falls back to the broker transport when omitted. */
  saveSetting?: (key: string, value: SettingValue) => Promise<void>;
  /** Registers a disposer on the activation scope. */
  onDispose: (key: string, dispose: Disposer) => void;
  /** On-demand `backgroundTask` runs of this package (host feature `taskRuns`). */
  tasks?: HostTasks;
};

function unavailable(): never {
  throw new HostCallError('host_unavailable');
}

const rejecting = (): Promise<never> =>
  Promise.reject(new HostCallError('host_unavailable'));

/** Every call rejects: no transport is wired. */
const UNAVAILABLE_DATA: HostData = {
  tasks: { get: rejecting, list: rejecting, update: rejecting },
  sessions: {
    get: rejecting,
    list: rejecting,
    plan: rejecting,
    journal: rejecting,
    search: rejecting,
    start: rejecting,
    fork: rejecting,
    import: rejecting,
    submit: rejecting,
    rename: rejecting,
    setTask: rejecting,
    share: rejecting,
    revokeShare: rejecting,
    cost: rejecting,
  },
  documents: { read: rejecting, write: rejecting },
  memory: { read: rejecting, write: rejecting },
  attachments: { read: rejecting },
  runtimes: { status: rejecting },
  connections: { call: rejecting, manage: rejecting },
  network: { connect: rejecting },
  secrets: { use: rejecting },
  curator: { proposeDraft: rejecting },
  dictation: { transcribe: rejecting },
  messages: { post: rejecting },
  model: { complete: rejecting },
};

const UNAVAILABLE_STORAGE: Storage = {
  get: rejecting,
  set: rejecting,
  delete: rejecting,
  list: rejecting,
};

function manifestSettings(
  input: PackageHostInput,
  scope: BrokerScope
): Settings {
  const defaults = new Map<string, SettingValue>(
    (input.manifest.settings ?? []).map((s) => [
      s.key,
      s.default as SettingValue,
    ])
  );
  const overrides = new Map<string, SettingValue>();
  const listeners = new Set<(key: string) => void>();
  const onDispose = input.onDispose;
  let seq = 0;
  return {
    get: <T extends SettingValue = SettingValue>(key: string): T => {
      // Only declared keys: a package cannot read another package's values.
      if (!defaults.has(key)) unavailable();
      if (overrides.has(key)) return overrides.get(key) as T;
      return (input.storedSetting?.(key) ?? defaults.get(key)) as T;
    },
    set: async (key: string, value: SettingValue): Promise<void> => {
      if (scope.context.signal.aborted) throw new HostCallError('deactivated');
      if (!defaults.has(key)) throw new HostCallError('invalid_input');
      if (input.saveSetting) {
        authorizeLocal(scope, 'settings.write');
        await input.saveSetting(key, value);
      } else if (input.transport) {
        await saveBrokeredSetting(scope, input.transport, key, value);
      } else {
        throw new HostCallError('host_unavailable');
      }
      overrides.set(key, structuredClone(value));
      for (const listener of [...listeners]) listener(key);
    },
    onChange: (listener: (key: string) => void) => {
      const id = `settings:${seq++}`;
      listeners.add(listener);
      const dispose = () => {
        listeners.delete(listener);
      };
      onDispose(id, dispose);
      return dispose;
    },
  };
}

export function createPackageHost(input: PackageHostInput): Host {
  const context: ActivationContext = {
    packageId: input.manifest.id,
    version: input.manifest.version,
    profileId: input.profileId,
    installId: input.installId,
    locale: input.locale,
    signal: input.signal,
  };
  const scope: BrokerScope = {
    // The package also sees this object. Keep its identity and signal fixed.
    context: Object.freeze(context),
    packagePolicy: input.packagePolicy,
    declared: new Set(input.manifest.permissions.map((p) => p.capability)),
    granted: () => new Set(input.granted()),
  };
  const broker = input.transport
    ? createPackageBroker(scope, input.transport)
    : undefined;
  const log =
    (level: 'info' | 'warn' | 'error') =>
    (code: string, fields?: Record<string, string | number | boolean>) =>
      input.log?.(level, code, fields);
  const openBeside = async (target: ObjectRef, beside: ObjectRef) => {
    if (scope.context.signal.aborted) throw new HostCallError('deactivated');
    if (scope.packagePolicy) authorize(scope, 'ui.split');
    if (!input.openBeside) throw new HostCallError('host_unavailable');
    await input.openBeside(
      { type: target.type, id: target.id, title: target.title },
      { type: beside.type, id: beside.id, title: beside.title },
      scope.context.signal
    );
  };
  const createsFileTypes = new Set(input.createsFileTypes ?? []);
  const createDocument = input.createDocument;
  const documents: HostDocuments | undefined =
    createDocument && createsFileTypes.size > 0
      ? {
          create: async (request) => {
            if (scope.context.signal.aborted) {
              throw new HostCallError('deactivated');
            }
            if (!hasCapability(scope, 'documents.write')) {
              throw new HostCallError('permission_denied', 'documents.write');
            }
            const name = request.name.trim();
            if (
              !name ||
              !createsFileTypes.has(request.fileType) ||
              !(request.bytes instanceof Uint8Array)
            ) {
              throw new HostCallError('invalid_input');
            }
            return createDocument(
              { name, fileType: request.fileType, bytes: request.bytes },
              scope.context.signal
            );
          },
        }
      : undefined;
  return {
    context,
    ui: {
      open: input.open,
      toast: (messageKey, values) =>
        input.toast?.(input.translate(messageKey, values)),
      t: input.translate,
      openBeside,
    },
    data: broker?.data ?? UNAVAILABLE_DATA,
    storage: broker?.storage ?? UNAVAILABLE_STORAGE,
    permissions: {
      has: (capability) => hasCapability(scope, capability),
      // Grants change through the effective set; losing a required grant
      // disables the package, so a listener never outlives its activation.
      onChange: () => () => {},
    },
    settings: manifestSettings(input, scope),
    log: { info: log('info'), warn: log('warn'), error: log('error') },
    tasks: input.tasks,
    documents,
  };
}
