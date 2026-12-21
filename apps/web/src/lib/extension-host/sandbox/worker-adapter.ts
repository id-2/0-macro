/**
 * Main-thread adapter turning an external runtime Web Worker bundle (or an
 * injected `SandboxTransportFactory`) into a `RuntimeExtensionEntry` compatible
 * with `createExtensionHost`.
 *
 * Security invariants:
 * - Enforces strict same-origin or allowlisted `https:` / same-origin `blob:`
 *   bundle URLs; never runs `eval` or `new Function` on the main thread.
 * - Verifies SHA-256 bundle integrity before spawning a Worker and boots real
 *   Workers from the verified byte buffer (`Blob` URL) to prevent TOCTOU swaps.
 * - Routes worker `hostCall` requests exclusively through the main-thread
 *   capability-gated `PackageHost` with per-call `AbortController` lifecycles.
 * - Enforces `HOST_TIME_CAP_MS` timeouts and guarantees `worker.terminate()`
 *   plus full listener/port cleanup on deactivation or failure.
 */
import { fireAndForget } from '@core/util/fireAndForget';
import type {
  CallErrorCode,
  ChatCardProps,
  ComponentProps,
  ComposerSourceRequest,
  CssTokenName,
  Host,
  HostEvent,
  ObjectRef,
  SettingValue,
  SidebarGroupProjection,
  SidebarTarget,
  SlotProps,
  StyleSlotTarget,
  TransformTarget,
} from '@rox-one/extension-sdk';
import type { Disposer } from '../core/disposal-scope';
import { HOST_TIME_CAP_MS, webHandlerName } from '../core/rules';
import type {
  Contribution,
  ExtensionErrorCode,
  ExtensionModule,
  HostManifest,
  PackageId,
  RuntimeExtensionEntry,
} from '../core/types';
import { HostCallError } from '../primitives/host-call-error';
import {
  type FieldReader,
  keepsContract,
  type TransformOutput,
  type TransformView,
} from '../primitives/transforms';
import {
  SandboxRemoteView,
  type SandboxViewActionEvent,
} from './declarative-view';
import {
  type HostCallTarget,
  type HostToWorkerMessage,
  isAllowedHostCall,
  parseSandboxTransformOutput,
  parseWorkerToHostMessage,
  SANDBOX_CHANNEL,
  SANDBOX_PROTOCOL_VERSION,
  type SandboxRenderViewRequest,
  type SandboxSettingDeclaration,
  type SandboxSidebarGroupResult,
  type SandboxTransformInput,
  type SandboxTransformItem,
  type SandboxTransformScalar,
} from './protocol';

export { SandboxDeclarativeView } from './declarative-view';

export class SandboxLoadError extends Error {
  readonly code: 'CHUNK_LOAD_FAILED' | 'CONTRACT_VIOLATION';

  constructor(
    code: 'CHUNK_LOAD_FAILED' | 'CONTRACT_VIOLATION',
    message: string
  ) {
    super(message);
    this.name = 'SandboxLoadError';
    this.code = code;
  }
}

export class SandboxRpcError extends Error {
  readonly code: ExtensionErrorCode | CallErrorCode | 'handler_error';
  readonly timeout: boolean;

  constructor(
    code: ExtensionErrorCode | CallErrorCode | 'handler_error',
    message: string,
    timeout = false
  ) {
    super(message);
    this.name = 'SandboxRpcError';
    this.code = code;
    this.timeout = timeout;
  }
}

export type SandboxUrlPolicy = {
  /** Defaults to `window.location.origin` when available. */
  readonly baseOrigin?: string;
  /** Explicit external `https:` origins allowed to serve signed plugin bundles. */
  readonly allowedOrigins?: readonly string[];
  /** Defaults to `true` for same-origin / allowlisted-origin `blob:` URLs. */
  readonly allowBlobUrls?: boolean;
};

export type SandboxWorkerConnection = {
  postMessage(message: HostToWorkerMessage): void;
  onMessage(listener: (message: unknown) => void): Disposer;
  onError?(listener: (error: unknown) => void): Disposer;
  terminate(): void;
};

export type SandboxTransportFactoryInput = {
  readonly id: PackageId;
  readonly version: string;
  readonly bundleUrl: string;
  readonly originalBundleUrl: string;
  readonly verifiedBytes?: Uint8Array;
};

export type SandboxTransportFactory = (
  input: SandboxTransportFactoryInput
) => SandboxWorkerConnection | Promise<SandboxWorkerConnection>;

export type SandboxBundleFetcher = (
  url: string,
  options: { signal?: AbortSignal }
) => Promise<Uint8Array>;

export type WorkerExtensionEntryOptions = {
  readonly id: PackageId;
  readonly version: string;
  readonly bundleUrl: string;
  readonly manifest?: HostManifest;
  /** Expected SHA-256 digest (`<64-hex>`, `sha256-<64-hex>`, or SRI `sha256-<base64>`). */
  readonly integritySha256?: string;
  readonly urlPolicy?: SandboxUrlPolicy;
  readonly transportFactory?: SandboxTransportFactory;
  readonly fetchBundle?: SandboxBundleFetcher;
  /** Defaults to `HOST_TIME_CAP_MS`. */
  readonly timeCapMs?: number;
  /** Grace window for cooperative `deactivate` RPC before `terminate()`. */
  readonly deactivateTimeoutMs?: number;
};

export type WorkerExtensionEntry = RuntimeExtensionEntry & {
  /** Runs a named worker transform handler over structured-clone RPC. */
  runTransform(
    transformName: string,
    input: SandboxTransformInput
  ): Promise<TransformOutput>;
  /**
   * Runs a named worker transform over host items and enforces `keepsContract`
   * (no invented or duplicate item ids). Falls back to unmodified items and
   * calls `onViolation` when the worker violates the contract.
   */
  applyTransform<T>(input: {
    transformName: string;
    target: TransformTarget;
    items: readonly T[];
    idOf: (item: T) => string;
    fieldsOf: (
      item: T
    ) => Readonly<
      Record<
        string,
        SandboxTransformScalar | readonly SandboxTransformScalar[] | undefined
      >
    >;
    read?: FieldReader<T>;
    showHidden?: boolean;
    onViolation?: (error: Error) => void;
  }): Promise<TransformView<T>>;
  /** True while an active worker connection is live. */
  isActive(): boolean;
  /** Force-terminates any live worker connection immediately. */
  terminate(): void;
};

function defaultBaseOrigin(): string {
  if (
    typeof window !== 'undefined' &&
    typeof window.location?.origin === 'string' &&
    window.location.origin !== '' &&
    window.location.origin !== 'null'
  ) {
    return window.location.origin;
  }
  return 'https://rox.local';
}

function normalizeAllowedOrigins(
  baseOrigin: string,
  allowedOrigins?: readonly string[]
): Set<string> {
  const allowed = new Set<string>([baseOrigin]);
  for (const raw of allowedOrigins ?? []) {
    let parsed: URL;
    try {
      parsed = new URL(raw);
    } catch {
      throw new SandboxLoadError(
        'CONTRACT_VIOLATION',
        'Invalid origin in SandboxUrlPolicy.allowedOrigins'
      );
    }
    if (parsed.protocol !== 'https:') {
      throw new SandboxLoadError(
        'CONTRACT_VIOLATION',
        'Cross-origin worker allowlist entries must use https:'
      );
    }
    allowed.add(parsed.origin);
  }
  return allowed;
}

/**
 * Enforces same-origin or allowlisted `https:` / `blob:` worker script URLs.
 * Rejects `javascript:`, `data:`, `file:`, credentialed URLs, and untrusted origins.
 */
export function validateSandboxBundleUrl(
  bundleUrl: string,
  policy?: SandboxUrlPolicy
): string {
  const trimmed = bundleUrl.trim();
  if (trimmed.length === 0) {
    throw new SandboxLoadError('CONTRACT_VIOLATION', 'Empty worker bundle URL');
  }
  const baseOrigin = policy?.baseOrigin ?? defaultBaseOrigin();
  const allowedOrigins = normalizeAllowedOrigins(
    baseOrigin,
    policy?.allowedOrigins
  );

  if (trimmed.startsWith('blob:')) {
    if (policy?.allowBlobUrls === false) {
      throw new SandboxLoadError(
        'CONTRACT_VIOLATION',
        'Blob worker bundle URLs are disabled by policy'
      );
    }
    const inner = trimmed.slice('blob:'.length);
    let innerUrl: URL;
    try {
      innerUrl = new URL(inner);
    } catch {
      throw new SandboxLoadError(
        'CONTRACT_VIOLATION',
        'Opaque or malformed blob worker bundle URL'
      );
    }
    if (!allowedOrigins.has(innerUrl.origin)) {
      throw new SandboxLoadError(
        'CONTRACT_VIOLATION',
        'Disallowed blob origin for worker bundle'
      );
    }
    return trimmed;
  }

  let parsed: URL;
  try {
    parsed = new URL(trimmed, baseOrigin);
  } catch {
    throw new SandboxLoadError(
      'CONTRACT_VIOLATION',
      'Malformed worker bundle URL'
    );
  }

  if (parsed.username !== '' || parsed.password !== '') {
    throw new SandboxLoadError(
      'CONTRACT_VIOLATION',
      'Credentials are forbidden in worker bundle URLs'
    );
  }

  if (parsed.origin === baseOrigin) {
    if (
      parsed.protocol === 'https:' ||
      parsed.protocol === 'http:' ||
      parsed.protocol === 'tauri:'
    ) {
      return parsed.toString();
    }
    throw new SandboxLoadError(
      'CONTRACT_VIOLATION',
      'Unsupported URL scheme for worker bundle'
    );
  }

  if (parsed.protocol === 'https:' && allowedOrigins.has(parsed.origin)) {
    return parsed.toString();
  }

  throw new SandboxLoadError(
    'CONTRACT_VIOLATION',
    'Worker bundle origin is not allowlisted'
  );
}

function decodeExpectedSha256(expected: string): Uint8Array {
  const trimmed = expected.trim();
  const withoutPrefix = trimmed.startsWith('sha256-')
    ? trimmed.slice('sha256-'.length)
    : trimmed;

  if (/^[0-9a-fA-F]{64}$/.test(withoutPrefix)) {
    const out = new Uint8Array(32);
    for (let i = 0; i < 32; i += 1) {
      out[i] = Number.parseInt(withoutPrefix.slice(i * 2, i * 2 + 2), 16);
    }
    return out;
  }

  if (
    trimmed.startsWith('sha256-') &&
    /^[A-Za-z0-9+/]{43}=?$/.test(withoutPrefix)
  ) {
    const binary = atob(withoutPrefix);
    if (binary.length === 32) {
      const out = new Uint8Array(32);
      for (let i = 0; i < 32; i += 1) {
        out[i] = binary.charCodeAt(i);
      }
      return out;
    }
  }

  throw new SandboxLoadError(
    'CONTRACT_VIOLATION',
    'Malformed SHA-256 integrity digest'
  );
}

function constantTimeEquals(a: Uint8Array, b: Uint8Array): boolean {
  if (a.byteLength !== b.byteLength) return false;
  let diff = 0;
  for (let i = 0; i < a.byteLength; i += 1) {
    diff |= (a[i] ?? 0) ^ (b[i] ?? 0);
  }
  return diff === 0;
}

/**
 * Computes SHA-256 over `bytes` via Web Crypto and verifies constant-time
 * equality with `expectedIntegrity`.
 */
export async function verifySandboxBundleIntegrity(
  bytes: Uint8Array,
  expectedIntegrity: string
): Promise<void> {
  const expected = decodeExpectedSha256(expectedIntegrity);
  // Copy into a current-realm ArrayBuffer so Web Crypto succeeds under vmForks/jsdom.
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const digestBuffer = await crypto.subtle.digest('SHA-256', copy.buffer);
  const actual = new Uint8Array(digestBuffer);
  if (!constantTimeEquals(actual, expected)) {
    throw new SandboxLoadError(
      'CHUNK_LOAD_FAILED',
      'Worker bundle SHA-256 integrity mismatch'
    );
  }
}

const defaultFetchBundle: SandboxBundleFetcher = async (url, options) => {
  let response: Response;
  try {
    response = await fetch(url, {
      method: 'GET',
      credentials: 'same-origin',
      signal: options.signal,
    });
  } catch {
    throw new SandboxLoadError(
      'CHUNK_LOAD_FAILED',
      'Failed to fetch worker bundle'
    );
  }
  if (!response.ok) {
    throw new SandboxLoadError(
      'CHUNK_LOAD_FAILED',
      `Worker bundle HTTP ${response.status}`
    );
  }
  const buffer = await response.arrayBuffer();
  return new Uint8Array(buffer);
};

/**
 * Wraps a `MessagePort` as a `SandboxWorkerConnection` for dependency-injected
 * unit tests and custom `MessageChannel` transports.
 */
export function createMessagePortConnection(
  port: MessagePort,
  options?: { readonly onTerminate?: () => void }
): SandboxWorkerConnection {
  const listeners = new Set<(event: MessageEvent<unknown>) => void>();
  let terminated = false;

  return {
    postMessage(message) {
      if (terminated) return;
      port.postMessage(message);
    },
    onMessage(listener) {
      if (terminated) return () => {};
      const wrapped = (event: MessageEvent<unknown>) => {
        listener(event.data);
      };
      listeners.add(wrapped);
      port.addEventListener('message', wrapped);
      port.start();
      return () => {
        listeners.delete(wrapped);
        port.removeEventListener('message', wrapped);
      };
    },
    terminate() {
      if (terminated) return;
      terminated = true;
      for (const wrapped of [...listeners]) {
        port.removeEventListener('message', wrapped);
      }
      listeners.clear();
      port.close();
      options?.onTerminate?.();
    },
  };
}

/**
 * Lazily constructs a dedicated module Web Worker. When `verifiedBytes` is
 * present, boots the Worker from an ephemeral `Blob` URL so the browser never
 * performs an unverified second fetch.
 */
export const createDedicatedWorkerConnection: SandboxTransportFactory = (
  input
) => {
  let blobUrl: string | undefined;
  let scriptUrl = input.bundleUrl;
  if (input.verifiedBytes) {
    const copy = new Uint8Array(input.verifiedBytes.byteLength);
    copy.set(input.verifiedBytes);
    blobUrl = URL.createObjectURL(
      new Blob([copy.buffer], { type: 'text/javascript' })
    );
    scriptUrl = blobUrl;
  }

  const worker = new Worker(scriptUrl, {
    type: 'module',
    name: `rox-ext:${input.id}@${input.version}`,
  });
  const messageListeners = new Set<(event: MessageEvent<unknown>) => void>();
  const errorListeners = new Set<(event: ErrorEvent) => void>();
  let terminated = false;

  return {
    postMessage(message) {
      if (terminated) return;
      worker.postMessage(message);
    },
    onMessage(listener) {
      if (terminated) return () => {};
      const wrapped = (event: MessageEvent<unknown>) => {
        listener(event.data);
      };
      messageListeners.add(wrapped);
      worker.addEventListener('message', wrapped);
      return () => {
        messageListeners.delete(wrapped);
        worker.removeEventListener('message', wrapped);
      };
    },
    onError(listener) {
      if (terminated) return () => {};
      const wrapped = (event: ErrorEvent) => {
        listener(event.error ?? new Error(event.message || 'Worker error'));
      };
      errorListeners.add(wrapped);
      worker.addEventListener('error', wrapped);
      return () => {
        errorListeners.delete(wrapped);
        worker.removeEventListener('error', wrapped);
      };
    },
    terminate() {
      if (terminated) return;
      terminated = true;
      for (const wrapped of [...messageListeners]) {
        worker.removeEventListener('message', wrapped);
      }
      messageListeners.clear();
      for (const wrapped of [...errorListeners]) {
        worker.removeEventListener('error', wrapped);
      }
      errorListeners.clear();
      worker.terminate();
      if (blobUrl) {
        URL.revokeObjectURL(blobUrl);
        blobUrl = undefined;
      }
    },
  };
};

async function executeHostCall(
  packageHost: Host,
  target: HostCallTarget,
  method: string,
  args: readonly unknown[],
  signal: AbortSignal
): Promise<unknown> {
  if (signal.aborted || packageHost.context.signal.aborted) {
    throw new HostCallError('deactivated');
  }
  if (!isAllowedHostCall(target, method)) {
    throw new HostCallError('invalid_input');
  }

  let abortCleanup = () => {};
  const abortPromise = new Promise<never>((_, reject) => {
    const onAbort = () => reject(new HostCallError('deactivated'));
    signal.addEventListener('abort', onAbort, { once: true });
    abortCleanup = () => signal.removeEventListener('abort', onAbort);
  });

  const invoke = async (): Promise<unknown> => {
    switch (target) {
      case 'data': {
        const [group, fnName] = method.split('.') as [string, string];
        const groupRecord = (
          packageHost.data as unknown as Record<
            string,
            Record<string, (...a: unknown[]) => Promise<unknown>>
          >
        )[group];
        const fn = groupRecord?.[fnName];
        if (typeof fn !== 'function') throw new HostCallError('not_found');
        return fn(...args);
      }
      case 'storage': {
        const fn = (
          packageHost.storage as unknown as Record<
            string,
            (...a: unknown[]) => Promise<unknown>
          >
        )[method];
        if (typeof fn !== 'function') throw new HostCallError('not_found');
        return fn(...args);
      }
      case 'settings': {
        const [key, value] = args;
        if (typeof key !== 'string') throw new HostCallError('invalid_input');
        await packageHost.settings.set(key, value as SettingValue);
        return undefined;
      }
      case 'ui': {
        if (method === 'open') {
          const [contributionId, targetRef] = args;
          if (typeof contributionId !== 'string') {
            throw new HostCallError('invalid_input');
          }
          await packageHost.ui.open(
            contributionId,
            targetRef as ObjectRef | undefined
          );
          return undefined;
        }
        if (method === 'openBeside') {
          const [targetRef, besideRef] = args;
          if (
            typeof targetRef !== 'object' ||
            targetRef === null ||
            typeof besideRef !== 'object' ||
            besideRef === null
          ) {
            throw new HostCallError('invalid_input');
          }
          await packageHost.ui.openBeside(
            targetRef as ObjectRef,
            besideRef as ObjectRef
          );
          return undefined;
        }
        const [messageKey, values] = args;
        if (typeof messageKey !== 'string') {
          throw new HostCallError('invalid_input');
        }
        packageHost.ui.toast(
          messageKey,
          values as Record<string, string | number> | undefined
        );
        return undefined;
      }
    }
  };

  try {
    return await Promise.race([invoke(), abortPromise]);
  } finally {
    abortCleanup();
  }
}

function extractTargetFromSlotProps(
  slotProps: Readonly<Record<string, unknown>>
): ObjectRef | undefined {
  const candidate = slotProps.target;
  if (
    typeof candidate === 'object' &&
    candidate !== null &&
    typeof (candidate as { type?: unknown }).type === 'string' &&
    typeof (candidate as { id?: unknown }).id === 'string' &&
    typeof (candidate as { title?: unknown }).title === 'string'
  ) {
    return candidate as ObjectRef;
  }
  return undefined;
}

function contributionsByHandler(
  manifest: HostManifest | undefined
): Map<string, Contribution> {
  const map = new Map<string, Contribution>();
  if (!manifest) return map;
  for (const contribution of manifest.contributions) {
    const name = webHandlerName(contribution);
    if (name !== undefined) {
      map.set(name, contribution);
    }
  }
  return map;
}

function readSettingsSnapshot(
  manifest: HostManifest | undefined,
  host: Host
): {
  declaredSettings: SandboxSettingDeclaration[];
  settings: Record<string, SettingValue>;
} {
  const declaredSettings: SandboxSettingDeclaration[] = [];
  const settings: Record<string, SettingValue> = {};
  for (const decl of manifest?.settings ?? []) {
    const defaultValue = decl.default as SettingValue;
    declaredSettings.push({ key: decl.key, defaultValue });
    try {
      settings[decl.key] = host.settings.get(decl.key);
    } catch {
      settings[decl.key] = defaultValue;
    }
  }
  return { declaredSettings, settings };
}

type PendingRpcRequest = {
  timer: ReturnType<typeof setTimeout>;
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
};

type LiveWorkerSession = {
  connection: SandboxWorkerConnection;
  isTerminated: () => boolean;
  terminate: () => void;
  sendRequest: (
    build: (requestId: string) => HostToWorkerMessage,
    options?: { capMs?: number; signal?: AbortSignal }
  ) => Promise<unknown>;
  bindHost: (host: Host) => void;
};

function createLiveWorkerSession(
  connection: SandboxWorkerConnection,
  defaultCapMs: number
): LiveWorkerSession {
  const pendingRequests = new Map<string, PendingRpcRequest>();
  const activeHostCalls = new Map<string, AbortController>();
  let currentHost: Host | undefined;
  let requestSeq = 0;
  let terminated = false;

  let offMessage: Disposer = () => {};
  let offError: Disposer = () => {};

  const terminate = () => {
    if (terminated) return;
    terminated = true;
    currentHost = undefined;
    offMessage();
    offError();
    for (const [, controller] of activeHostCalls) {
      controller.abort();
    }
    activeHostCalls.clear();
    for (const [, pending] of pendingRequests) {
      clearTimeout(pending.timer);
      pending.reject(new SandboxRpcError('deactivated', 'Worker terminated'));
    }
    pendingRequests.clear();
    connection.terminate();
  };

  const handleWorkerHostCall = async (
    callId: string,
    target: HostCallTarget,
    method: string,
    args: readonly unknown[]
  ): Promise<void> => {
    const host = currentHost;
    if (terminated || !host || host.context.signal.aborted) {
      if (!terminated) {
        connection.postMessage({
          channel: SANDBOX_CHANNEL,
          kind: 'hostCallResult',
          callId,
          ok: false,
          error: { code: 'deactivated', message: 'deactivated' },
        });
      }
      return;
    }

    const controller = new AbortController();
    const onHostAbort = () => controller.abort();
    host.context.signal.addEventListener('abort', onHostAbort, { once: true });
    activeHostCalls.set(callId, controller);

    try {
      const value = await executeHostCall(
        host,
        target,
        method,
        args,
        controller.signal
      );
      if (terminated) return;
      connection.postMessage({
        channel: SANDBOX_CHANNEL,
        kind: 'hostCallResult',
        callId,
        ok: true,
        value,
      });
    } catch (error) {
      if (terminated) return;
      if (error instanceof HostCallError) {
        connection.postMessage({
          channel: SANDBOX_CHANNEL,
          kind: 'hostCallResult',
          callId,
          ok: false,
          error: {
            code: error.code,
            ...(error.capability ? { capability: error.capability } : {}),
            message: error.message,
          },
        });
      } else {
        connection.postMessage({
          channel: SANDBOX_CHANNEL,
          kind: 'hostCallResult',
          callId,
          ok: false,
          error: {
            code: 'host_unavailable',
            message: 'Host call failed',
          },
        });
      }
    } finally {
      activeHostCalls.delete(callId);
      host.context.signal.removeEventListener('abort', onHostAbort);
    }
  };

  offMessage = connection.onMessage((raw) => {
    if (terminated) return;
    const message = parseWorkerToHostMessage(raw);
    if (!message) return;

    switch (message.kind) {
      case 'initResult': {
        const pending = pendingRequests.get(message.requestId);
        if (!pending) return;
        pendingRequests.delete(message.requestId);
        clearTimeout(pending.timer);
        pending.resolve(message);
        return;
      }
      case 'response': {
        const pending = pendingRequests.get(message.requestId);
        if (!pending) return;
        pendingRequests.delete(message.requestId);
        clearTimeout(pending.timer);
        if (message.ok) {
          pending.resolve(message.value);
        } else {
          pending.reject(
            new SandboxRpcError(message.error.code, message.error.message)
          );
        }
        return;
      }
      case 'hostCall':
        fireAndForget(
          handleWorkerHostCall(
            message.callId,
            message.target,
            message.method,
            message.args
          ),
          'extension-host'
        );
        return;
      case 'abortCall':
        activeHostCalls.get(message.targetRequestId)?.abort();
        activeHostCalls.delete(message.targetRequestId);
        return;
      case 'hostLog':
        currentHost?.log[message.level](
          message.code,
          message.fields ? { ...message.fields } : undefined
        );
        return;
    }
  });

  if (connection.onError) {
    offError = connection.onError((error) => {
      if (terminated) return;
      for (const [, pending] of pendingRequests) {
        clearTimeout(pending.timer);
        pending.reject(
          error instanceof Error ? error : new Error('Worker runtime error')
        );
      }
      pendingRequests.clear();
    });
  }

  const sendRequest = (
    build: (requestId: string) => HostToWorkerMessage,
    options?: { capMs?: number; signal?: AbortSignal }
  ): Promise<unknown> => {
    if (terminated || options?.signal?.aborted) {
      return Promise.reject(
        new SandboxRpcError('deactivated', 'Worker session is not active')
      );
    }
    const requestId = `hr-${++requestSeq}`;
    const capMs = options?.capMs ?? defaultCapMs;

    return new Promise<unknown>((resolve, reject) => {
      let removeAbortListener = () => {};

      const timer = setTimeout(() => {
        if (!pendingRequests.delete(requestId)) return;
        removeAbortListener();
        if (!terminated) {
          connection.postMessage({
            channel: SANDBOX_CHANNEL,
            kind: 'abortCall',
            targetRequestId: requestId,
          });
        }
        reject(
          new SandboxRpcError(
            'HANDLER_TIMEOUT',
            `Worker request ${requestId} exceeded ${capMs} ms`,
            true
          )
        );
      }, capMs);

      if (options?.signal) {
        const onSignalAbort = () => {
          if (!pendingRequests.delete(requestId)) return;
          clearTimeout(timer);
          if (!terminated) {
            connection.postMessage({
              channel: SANDBOX_CHANNEL,
              kind: 'abortCall',
              targetRequestId: requestId,
            });
          }
          reject(new SandboxRpcError('deactivated', 'Request aborted'));
        };
        options.signal.addEventListener('abort', onSignalAbort, { once: true });
        removeAbortListener = () =>
          options.signal?.removeEventListener('abort', onSignalAbort);
      }

      pendingRequests.set(requestId, {
        timer,
        resolve: (val) => {
          removeAbortListener();
          resolve(val);
        },
        reject: (err) => {
          removeAbortListener();
          reject(err);
        },
      });

      connection.postMessage(build(requestId));
    });
  };

  return {
    connection,
    isTerminated: () => terminated,
    terminate,
    sendRequest,
    bindHost: (host) => {
      currentHost = host;
    },
  };
}

/**
 * Creates a `WorkerExtensionEntry` compatible with `createExtensionHost` and
 * `host.registerRuntimeEntry(entry)`.
 */
export function createWorkerExtensionEntry(
  options: WorkerExtensionEntryOptions
): WorkerExtensionEntry {
  const timeCapMs = options.timeCapMs ?? HOST_TIME_CAP_MS;
  const deactivateCapMs =
    options.deactivateTimeoutMs ?? Math.min(timeCapMs, 1_000);
  const transportFactory =
    options.transportFactory ?? createDedicatedWorkerConnection;
  const fetchBundle = options.fetchBundle ?? defaultFetchBundle;
  const byHandler = contributionsByHandler(options.manifest);

  let currentSession: LiveWorkerSession | undefined;

  const terminateCurrent = () => {
    const session = currentSession;
    currentSession = undefined;
    session?.terminate();
  };

  const dispatchViewAction = async (
    session: LiveWorkerSession,
    handlerName: string,
    contributionId: string | undefined,
    event: SandboxViewActionEvent,
    target?: ObjectRef,
    callId?: string
  ): Promise<void> => {
    if (event.kind === 'command') {
      await session.sendRequest((requestId) => ({
        channel: SANDBOX_CHANNEL,
        kind: 'runCommand',
        requestId,
        handlerName: event.commandId,
      }));
      return;
    }
    await session.sendRequest((requestId) => ({
      channel: SANDBOX_CHANNEL,
      kind: 'runViewAction',
      requestId,
      handlerName,
      action: {
        actionId: event.actionId,
        ...(contributionId ? { contributionId } : {}),
        ...(target ? { target } : {}),
        ...(callId ? { callId } : {}),
      },
    }));
  };

  const buildContributionHandler = (
    session: LiveWorkerSession,
    handlerName: string,
    contribution: Contribution | undefined
  ): ExtensionModule['handlers'][string] => {
    if (!contribution || contribution.kind === 'command') {
      return (async (_host: Host) => {
        await session.sendRequest((requestId) => ({
          channel: SANDBOX_CHANNEL,
          kind: 'runCommand',
          requestId,
          handlerName,
          ...(contribution ? { contributionId: contribution.id } : {}),
        }));
      }) as ExtensionModule['handlers'][string];
    }

    switch (contribution.kind) {
      case 'objectAction':
        return (async (_host: Host, objects: ObjectRef[]) => {
          await session.sendRequest((requestId) => ({
            channel: SANDBOX_CHANNEL,
            kind: 'runObjectAction',
            requestId,
            handlerName,
            contributionId: contribution.id,
            objects,
          }));
        }) as ExtensionModule['handlers'][string];

      case 'eventHandler':
        return (async (_host: Host, event: HostEvent) => {
          await session.sendRequest((requestId) => ({
            channel: SANDBOX_CHANNEL,
            kind: 'emitEvent',
            requestId,
            handlerName,
            contributionId: contribution.id,
            event,
          }));
        }) as ExtensionModule['handlers'][string];

      case 'composerSource':
        return (async (_host: Host, request: ComposerSourceRequest) =>
          session.sendRequest((requestId) => ({
            channel: SANDBOX_CHANNEL,
            kind: 'runComposerSource',
            requestId,
            handlerName,
            contributionId: contribution.id,
            request,
          }))) as ExtensionModule['handlers'][string];

      case 'sidebarGroup':
        return (async (
          _host: Host,
          context: {
            readonly target: SidebarTarget;
            readonly items: readonly ObjectRef[];
          }
        ): Promise<SidebarGroupProjection> => {
          const raw = (await session.sendRequest((requestId) => ({
            channel: SANDBOX_CHANNEL,
            kind: 'runSidebarGroup',
            requestId,
            handlerName,
            contributionId: contribution.id,
            target: context.target,
            items: context.items,
          }))) as SandboxSidebarGroupResult;

          const bulkActions = raw.bulkActions?.map((action) => ({
            id: action.id,
            label: action.label,
            ...(action.destructive ? { destructive: true } : {}),
            run: async (itemIds: readonly string[]) => {
              await session.sendRequest((requestId) => ({
                channel: SANDBOX_CHANNEL,
                kind: 'runSidebarBulkAction',
                requestId,
                handlerName,
                actionId: action.id,
                itemIds,
              }));
            },
          }));
          return {
            groups: raw.groups,
            ...(bulkActions ? { bulkActions } : {}),
          };
        }) as ExtensionModule['handlers'][string];

      case 'styleSlot':
        return (async (
          _host: Host,
          context: { readonly slot: StyleSlotTarget }
        ): Promise<Partial<Record<CssTokenName, string>>> =>
          (await session.sendRequest((requestId) => ({
            channel: SANDBOX_CHANNEL,
            kind: 'runStyleSlot',
            requestId,
            handlerName,
            contributionId: contribution.id,
            slot: context.slot,
          }))) as Partial<
            Record<CssTokenName, string>
          >) as unknown as ExtensionModule['handlers'][string];

      case 'slot':
        return ((props: SlotProps) => {
          const slotPropsRecord = (props.props ?? {}) as Readonly<
            Record<string, unknown>
          >;
          const target =
            props.target ?? extractTargetFromSlotProps(slotPropsRecord);
          return SandboxRemoteView({
            packageId: options.id,
            request: (): SandboxRenderViewRequest => ({
              surface: 'slot',
              slot: props.slot,
              slotProps: slotPropsRecord,
              ...(target ? { target } : {}),
            }),
            fetchView: (view, signal) =>
              session.sendRequest(
                (requestId) => ({
                  channel: SANDBOX_CHANNEL,
                  kind: 'renderSlotView',
                  requestId,
                  handlerName,
                  contributionId: contribution.id,
                  view,
                }),
                { signal }
              ),
            onAction: (event) =>
              dispatchViewAction(
                session,
                handlerName,
                contribution.id,
                event,
                target
              ),
          });
        }) as ExtensionModule['handlers'][string];

      case 'panel':
      case 'settingsPage': {
        const surface = contribution.kind;
        return ((props: ComponentProps) =>
          SandboxRemoteView({
            packageId: options.id,
            request: (): SandboxRenderViewRequest => ({
              surface,
              ...(props.target ? { target: props.target } : {}),
            }),
            fetchView: (view, signal) =>
              session.sendRequest(
                (requestId) => ({
                  channel: SANDBOX_CHANNEL,
                  kind: 'renderSlotView',
                  requestId,
                  handlerName,
                  contributionId: contribution.id,
                  view,
                }),
                { signal }
              ),
            onAction: (event) =>
              dispatchViewAction(
                session,
                handlerName,
                contribution.id,
                event,
                props.target
              ),
          })) as ExtensionModule['handlers'][string];
      }

      case 'chatCard':
        return ((props: ChatCardProps) =>
          SandboxRemoteView({
            packageId: options.id,
            request: (): SandboxRenderViewRequest => ({
              surface: 'chatCard',
              callId: props.callId,
              result: props.result,
              canSubmit: typeof props.submit === 'function',
              ...(props.target ? { target: props.target } : {}),
            }),
            fetchView: (view, signal) =>
              session.sendRequest(
                (requestId) => ({
                  channel: SANDBOX_CHANNEL,
                  kind: 'renderSlotView',
                  requestId,
                  handlerName,
                  contributionId: contribution.id,
                  view,
                }),
                { signal }
              ),
            onAction: (event) =>
              dispatchViewAction(
                session,
                handlerName,
                contribution.id,
                event,
                props.target,
                props.callId
              ),
          })) as ExtensionModule['handlers'][string];

      case 'documentProvider':
        // A provider renders and writes the file in the tab; the sandbox has
        // no file handle. The boundary shows the built-in view instead.
        return (() => {
          throw new Error(
            'documentProvider is not supported in the Worker sandbox'
          );
        }) as ExtensionModule['handlers'][string];

      default:
        return (async () => {}) as ExtensionModule['handlers'][string];
    }
  };

  const runTransformOnActive = async (
    transformName: string,
    input: SandboxTransformInput
  ): Promise<TransformOutput> => {
    const session = currentSession;
    if (!session || session.isTerminated()) {
      throw new SandboxRpcError('deactivated', 'Worker session is not active');
    }
    const raw = await session.sendRequest((requestId) => ({
      channel: SANDBOX_CHANNEL,
      kind: 'runTransform',
      requestId,
      handlerName: transformName,
      input,
    }));
    const parsed = parseSandboxTransformOutput(raw);
    if (!parsed) {
      throw new SandboxRpcError(
        'CONTRACT_VIOLATION',
        'Invalid worker transform output shape'
      );
    }
    return parsed;
  };

  const load: RuntimeExtensionEntry['load'] = async (loadOptions) => {
    const signal = loadOptions?.signal;
    if (signal?.aborted) {
      throw new SandboxLoadError('CHUNK_LOAD_FAILED', 'Activation aborted');
    }

    const validatedUrl = validateSandboxBundleUrl(
      options.bundleUrl,
      options.urlPolicy
    );

    let verifiedBytes: Uint8Array | undefined;
    if (options.integritySha256 !== undefined) {
      verifiedBytes = await fetchBundle(validatedUrl, { signal });
      await verifySandboxBundleIntegrity(
        verifiedBytes,
        options.integritySha256
      );
    }
    if (signal?.aborted) {
      throw new SandboxLoadError('CHUNK_LOAD_FAILED', 'Activation aborted');
    }

    terminateCurrent();
    const connection = await transportFactory({
      id: options.id,
      version: options.version,
      bundleUrl: validatedUrl,
      originalBundleUrl: options.bundleUrl,
      ...(verifiedBytes ? { verifiedBytes } : {}),
    });

    const session = createLiveWorkerSession(connection, timeCapMs);
    currentSession = session;

    const onLoadAbort = () => {
      if (currentSession === session) currentSession = undefined;
      session.terminate();
    };
    signal?.addEventListener('abort', onLoadAbort, { once: true });

    let initResponse: Extract<
      ReturnType<typeof parseWorkerToHostMessage>,
      { kind: 'initResult' }
    >;
    try {
      initResponse = (await session.sendRequest(
        (requestId) => ({
          channel: SANDBOX_CHANNEL,
          kind: 'init',
          requestId,
          protocolVersion: SANDBOX_PROTOCOL_VERSION,
          packageId: options.id,
          version: options.version,
        }),
        { signal }
      )) as typeof initResponse;
    } catch (error) {
      signal?.removeEventListener('abort', onLoadAbort);
      if (currentSession === session) currentSession = undefined;
      session.terminate();
      throw error;
    }

    const handlers: Record<string, ExtensionModule['handlers'][string]> = {};
    for (const handlerName of initResponse.handlerNames) {
      handlers[handlerName] = buildContributionHandler(
        session,
        handlerName,
        byHandler.get(handlerName)
      );
    }

    const module: ExtensionModule = {
      handlers,
      activate: async (host: Host) => {
        session.bindHost(host);
        const onHostAbort = () => {
          if (currentSession === session) currentSession = undefined;
          session.terminate();
        };
        host.context.signal.addEventListener('abort', onHostAbort, {
          once: true,
        });

        const declaredCapabilities = (options.manifest?.permissions ?? []).map(
          (p) => p.capability
        );
        const grantedCapabilities = declaredCapabilities.filter((cap) =>
          host.permissions.has(cap)
        );
        const { declaredSettings, settings } = readSettingsSnapshot(
          options.manifest,
          host
        );

        const offPerm = host.permissions.onChange(() => {
          if (session.isTerminated()) return;
          const updated = declaredCapabilities.filter((cap) =>
            host.permissions.has(cap)
          );
          session.connection.postMessage({
            channel: SANDBOX_CHANNEL,
            kind: 'updateState',
            grantedCapabilities: updated,
          });
        });

        const offSettings = host.settings.onChange((key) => {
          if (session.isTerminated()) return;
          try {
            session.connection.postMessage({
              channel: SANDBOX_CHANNEL,
              kind: 'updateState',
              settings: { [key]: host.settings.get(key) },
            });
          } catch {
            // Undeclared keys are ignored.
          }
        });

        try {
          await session.sendRequest(
            (requestId) => ({
              channel: SANDBOX_CHANNEL,
              kind: 'activate',
              requestId,
              context: {
                packageId: host.context.packageId,
                version: host.context.version,
                profileId: host.context.profileId,
                installId: host.context.installId,
                locale: host.context.locale,
                namespace: options.manifest?.locales.namespace ?? options.id,
              },
              declaredCapabilities,
              grantedCapabilities,
              declaredSettings,
              settings,
            }),
            { signal: host.context.signal }
          );
        } catch (error) {
          offPerm();
          offSettings();
          host.context.signal.removeEventListener('abort', onHostAbort);
          if (currentSession === session) currentSession = undefined;
          session.terminate();
          throw error;
        }
      },
      deactivate: async (_host: Host) => {
        if (session.isTerminated()) return;
        try {
          await session.sendRequest(
            (requestId) => ({
              channel: SANDBOX_CHANNEL,
              kind: 'deactivate',
              requestId,
            }),
            { capMs: deactivateCapMs }
          );
        } catch (error) {
          if (!(error instanceof SandboxRpcError && error.timeout)) {
            throw error;
          }
        } finally {
          signal?.removeEventListener('abort', onLoadAbort);
          if (currentSession === session) currentSession = undefined;
          session.terminate();
        }
      },
      ...(initResponse.hasDiagnose
        ? {
            diagnose: async () =>
              (await session.sendRequest((requestId) => ({
                channel: SANDBOX_CHANNEL,
                kind: 'diagnose',
                requestId,
              }))) as { code: string; messageKey: string }[],
          }
        : {}),
    };

    return { default: module };
  };

  return {
    id: options.id,
    version: options.version,
    ...(options.manifest ? { manifest: options.manifest } : {}),
    load,
    runTransform: runTransformOnActive,
    applyTransform: async <T>(input: {
      transformName: string;
      target: TransformTarget;
      items: readonly T[];
      idOf: (item: T) => string;
      fieldsOf: (
        item: T
      ) => Readonly<
        Record<
          string,
          SandboxTransformScalar | readonly SandboxTransformScalar[] | undefined
        >
      >;
      showHidden?: boolean;
      onViolation?: (error: Error) => void;
    }): Promise<TransformView<T>> => {
      const byId = new Map(
        input.items.map((item) => [input.idOf(item), item] as const)
      );
      const inputIds = input.items.map(input.idOf);
      const serializedItems: SandboxTransformItem[] = input.items.map(
        (item) => ({
          id: input.idOf(item),
          fields: input.fieldsOf(item),
        })
      );

      let output: TransformOutput;
      try {
        output = await runTransformOnActive(input.transformName, {
          target: input.target,
          items: serializedItems,
          showHidden: input.showHidden ?? false,
        });
      } catch (error) {
        input.onViolation?.(
          error instanceof Error ? error : new Error('Worker transform failed')
        );
        return {
          items: [...input.items],
          hidden: [],
          decoration: () => undefined,
        };
      }

      if (!keepsContract(inputIds, output)) {
        input.onViolation?.(
          new SandboxRpcError(
            'CONTRACT_VIOLATION',
            'Worker transform violated the item id subset contract'
          )
        );
        return {
          items: [...input.items],
          hidden: [],
          decoration: () => undefined,
        };
      }

      return {
        items: output.ids.flatMap((id) => {
          const found = byId.get(id);
          return found === undefined ? [] : [found];
        }),
        hidden:
          output.hidden.length > 0
            ? [{ packageId: options.id, count: output.hidden.length }]
            : [],
        decoration: (id) => output.decorations[id],
      };
    },
    isActive: () =>
      currentSession !== undefined && !currentSession.isTerminated(),
    terminate: terminateCurrent,
  };
}
