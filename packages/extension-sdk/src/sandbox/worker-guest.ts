import type {
  ActivationContext,
  CallError,
  CallErrorCode,
  Capability,
  ComposerSourceRequest,
  ComposerSourceRow,
  CssTokenName,
  Dispose,
  Host,
  HostData,
  HostEvent,
  ObjectRef,
  Settings,
  SettingValue,
  SidebarGroupProjection,
  SidebarTarget,
  Storage,
  StyleSlotTarget,
} from '../index';
import {
  type HostCallTarget,
  type HostToWorkerMessage,
  SANDBOX_CHANNEL,
  SANDBOX_PROTOCOL_VERSION,
  type SandboxMessageEndpoint,
  type SandboxRenderViewRequest,
  type SandboxSidebarGroupResult,
  type SandboxTransformInput,
  type SandboxTransformOutput,
  type SandboxUiNode,
  type SandboxViewActionRequest,
  type SerializedSandboxError,
  validateSandboxUiNode,
  type WorkerToHostMessage,
} from './protocol';

export {
  isSafeSandboxImageSrc,
  isSafeSandboxLinkHref,
  SANDBOX_ICON_NAMES,
  SANDBOX_MAX_CODE_LENGTH,
  SANDBOX_UI_NODE_KINDS,
  type SandboxChartMark,
  type SandboxChartPoint,
  type SandboxChartSeries,
  type SandboxDiffFile,
  type SandboxDiffFileKind,
  type SandboxIconName,
  type SandboxListItem,
  type SandboxSelectOption,
  type SandboxStepItem,
  type SandboxStepStatus,
  type SandboxTabItem,
  type SandboxTableCell,
  type SandboxTableColumn,
  type SandboxTimelineItem,
  validateSandboxUiNode,
} from './protocol';

export class WorkerExtensionError extends Error implements CallError {
  override readonly name = 'ExtensionError' as const;
  readonly code: CallErrorCode;
  readonly capability?: Capability;

  constructor(code: CallErrorCode, capability?: Capability, message?: string) {
    super(message ?? (capability ? `${code}: ${capability}` : code));
    this.code = code;
    this.capability = capability;
  }
}

export interface WorkerDisposalScope {
  add(step: string, dispose: Dispose): Dispose;
  readonly signal: AbortSignal;
  disposed(): boolean;
  size(): number;
}

export interface WorkerEventBus {
  on<Payload = Record<string, unknown>>(
    topic: string,
    listener: (event: HostEvent<Payload>) => void | Promise<void>
  ): Dispose;
  listenerCount(topic?: string): number;
}

/**
 * The capability-gated `Host` surface exposed inside a sandboxed Web Worker,
 * extended with an activation-bound `scope` and `events.on` subscription API
 * without main-thread DOM access.
 */
export interface WorkerHost extends Host {
  readonly scope: WorkerDisposalScope;
  readonly events: WorkerEventBus;
}

export type WorkerCommandHandler = (
  host: WorkerHost,
  signal: AbortSignal
) => void | Promise<void>;

export type WorkerObjectActionHandler = (
  host: WorkerHost,
  objects: ObjectRef[],
  signal: AbortSignal
) => void | Promise<void>;

export type WorkerTransformHandler = (
  host: WorkerHost,
  input: SandboxTransformInput,
  signal: AbortSignal
) => SandboxTransformOutput | Promise<SandboxTransformOutput>;

export type WorkerViewHandler = (
  host: WorkerHost,
  request: SandboxRenderViewRequest,
  signal: AbortSignal
) => SandboxUiNode | Promise<SandboxUiNode>;

export type WorkerViewActionHandler = (
  host: WorkerHost,
  action: SandboxViewActionRequest,
  signal: AbortSignal
) => void | Promise<void>;

export type WorkerEventHandler = (
  host: WorkerHost,
  event: HostEvent,
  signal: AbortSignal
) => void | Promise<void>;

export type WorkerComposerSourceHandler = (
  host: WorkerHost,
  request: ComposerSourceRequest,
  signal: AbortSignal
) => readonly ComposerSourceRow[] | Promise<readonly ComposerSourceRow[]>;

export type WorkerSidebarGroupHandler = (
  host: WorkerHost,
  context: {
    readonly target: SidebarTarget;
    readonly items: readonly ObjectRef[];
  },
  signal: AbortSignal
) => SidebarGroupProjection | Promise<SidebarGroupProjection>;

export type WorkerStyleSlotHandler = (
  host: WorkerHost,
  context: { readonly slot: StyleSlotTarget },
  signal: AbortSignal
) =>
  | Partial<Record<CssTokenName, string>>
  | Promise<Partial<Record<CssTokenName, string>>>;

export type WorkerGenericHandler = (
  ...args: readonly never[]
) => unknown | Promise<unknown>;

export interface WorkerExtensionDefinition {
  readonly activate?: (host: WorkerHost) => void | Promise<void>;
  readonly deactivate?: (host: WorkerHost) => void | Promise<void>;
  readonly diagnose?: (
    host: WorkerHost
  ) => Promise<{ code: string; messageKey: string }[]>;
  readonly handlers?: Readonly<Record<string, WorkerGenericHandler>>;
  readonly commands?: Readonly<Record<string, WorkerCommandHandler>>;
  readonly objectActions?: Readonly<Record<string, WorkerObjectActionHandler>>;
  readonly transforms?: Readonly<Record<string, WorkerTransformHandler>>;
  readonly views?: Readonly<Record<string, WorkerViewHandler>>;
  readonly viewActions?: Readonly<Record<string, WorkerViewActionHandler>>;
  readonly events?: Readonly<Record<string, WorkerEventHandler>>;
  readonly composerSources?: Readonly<
    Record<string, WorkerComposerSourceHandler>
  >;
  readonly sidebarGroups?: Readonly<Record<string, WorkerSidebarGroupHandler>>;
  readonly styleSlots?: Readonly<Record<string, WorkerStyleSlotHandler>>;
}

export interface ExposeWorkerExtensionOptions {
  /** Overrides `globalThis` (used with `MessagePort` in unit tests). */
  readonly endpoint?: SandboxMessageEndpoint;
}

export type WorkerGuestHandle = Dispose & {
  readonly dispose: Dispose;
  readonly activeDisposers: () => number;
  readonly eventListeners: () => number;
};

const HOST_DATA_METHODS: readonly [string, readonly string[]][] = [
  ['tasks', ['get', 'list', 'update']],
  [
    'sessions',
    [
      'get',
      'list',
      'plan',
      'journal',
      'search',
      'start',
      'fork',
      'import',
      'submit',
      'rename',
      'setTask',
      'share',
      'revokeShare',
      'cost',
    ],
  ],
  ['documents', ['read', 'write']],
  ['memory', ['read', 'write']],
  ['attachments', ['read']],
  ['runtimes', ['status']],
  ['connections', ['call', 'manage']],
  ['network', ['connect']],
  ['secrets', ['use']],
  ['curator', ['proposeDraft']],
  ['dictation', ['transcribe']],
  ['messages', ['post']],
  ['model', ['complete']],
];

function swallowPromise(promise: Promise<unknown>): void {
  const run = async () => {
    try {
      await promise;
    } catch {
      // Fire-and-forget toast notification requires no caller error handling.
    }
  };
  void run();
}

function trimTrailingUndefined(args: readonly unknown[]): unknown[] {
  let end = args.length;
  while (end > 0 && args[end - 1] === undefined) {
    end -= 1;
  }
  return args.slice(0, end);
}

function interpolateTemplate(
  template: string,
  values?: Record<string, string | number>
): string {
  if (!values) return template;
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (full, key: string) => {
    const val = values[key];
    return val === undefined ? full : String(val);
  });
}

function serializeGuestError(error: unknown): SerializedSandboxError {
  if (
    typeof error === 'object' &&
    error !== null &&
    'name' in error &&
    (error as { name?: unknown }).name === 'ExtensionError' &&
    'code' in error &&
    typeof (error as { code?: unknown }).code === 'string'
  ) {
    const callErr = error as CallError;
    return {
      code: callErr.code,
      ...(callErr.capability ? { capability: callErr.capability } : {}),
      message: callErr.message,
    };
  }
  return {
    code: 'handler_error',
    message: error instanceof Error ? error.message : 'Worker handler failed',
  };
}

function isHostToWorkerMessage(raw: unknown): raw is HostToWorkerMessage {
  return (
    typeof raw === 'object' &&
    raw !== null &&
    (raw as { channel?: unknown }).channel === SANDBOX_CHANNEL &&
    typeof (raw as { kind?: unknown }).kind === 'string'
  );
}

function createWorkerScope(): WorkerDisposalScope & { disposeAll: () => void } {
  const controller = new AbortController();
  const entries: { step: string; dispose: Dispose }[] = [];
  let disposed = false;

  const add = (step: string, dispose: Dispose): Dispose => {
    if (disposed) {
      dispose();
      return () => {};
    }
    const entry = { step, dispose };
    entries.push(entry);
    let removed = false;
    return () => {
      if (removed) return;
      removed = true;
      const idx = entries.indexOf(entry);
      if (idx !== -1) entries.splice(idx, 1);
      dispose();
    };
  };

  const disposeAll = () => {
    if (disposed) return;
    disposed = true;
    controller.abort();
    while (entries.length > 0) {
      const next = entries.pop();
      if (!next) break;
      try {
        next.dispose();
      } catch {
        // LIFO disposal continues even if one disposer throws.
      }
    }
  };

  return {
    add,
    signal: controller.signal,
    disposed: () => disposed,
    size: () => entries.length,
    disposeAll,
  };
}

function resolveDefaultEndpoint(): SandboxMessageEndpoint {
  const candidate = globalThis as unknown as Partial<SandboxMessageEndpoint>;
  if (
    typeof candidate.postMessage !== 'function' ||
    typeof candidate.addEventListener !== 'function' ||
    typeof candidate.removeEventListener !== 'function'
  ) {
    throw new Error(
      'exposeWorkerExtension requires a DedicatedWorkerGlobalScope or explicit options.endpoint'
    );
  }
  return candidate as SandboxMessageEndpoint;
}

type ActiveGuestSession = {
  host: WorkerHost;
  scope: WorkerDisposalScope & { disposeAll: () => void };
  granted: Set<Capability>;
  settings: Map<string, SettingValue>;
  permissionListeners: Set<() => void>;
  settingsListeners: Set<(key: string) => void>;
  topicListeners: Map<string, Set<(event: HostEvent) => void | Promise<void>>>;
  bulkActions: Map<string, (ids: readonly string[]) => void | Promise<void>>;
};

/**
 * Binds an extension definition inside a `DedicatedWorkerGlobalScope` (or an
 * injected `MessagePort` endpoint) to the structured-clone sandbox RPC protocol.
 */
export function exposeWorkerExtension(
  definition: WorkerExtensionDefinition,
  options?: ExposeWorkerExtensionOptions
): WorkerGuestHandle {
  const endpoint = options?.endpoint ?? resolveDefaultEndpoint();
  let callSeq = 0;
  let active: ActiveGuestSession | undefined;
  let closed = false;

  const pendingHostCalls = new Map<
    string,
    {
      resolve: (value: unknown) => void;
      reject: (error: Error) => void;
    }
  >();
  const inboundControllers = new Map<string, AbortController>();

  const post = (message: WorkerToHostMessage) => {
    if (closed) return;
    endpoint.postMessage(message);
  };

  const callHost = <T = unknown>(
    target: HostCallTarget,
    method: string,
    args: readonly unknown[]
  ): Promise<T> => {
    if (closed || !active || active.scope.disposed()) {
      return Promise.reject(new WorkerExtensionError('deactivated'));
    }
    const callId = `wc-${++callSeq}`;
    return new Promise<T>((resolve, reject) => {
      pendingHostCalls.set(callId, {
        resolve: (val) => resolve(val as T),
        reject,
      });
      post({
        channel: SANDBOX_CHANNEL,
        kind: 'hostCall',
        callId,
        target,
        method,
        args: trimTrailingUndefined(args),
      });
    });
  };

  const buildHostData = (): HostData => {
    const root: Record<
      string,
      Record<string, (...a: unknown[]) => Promise<unknown>>
    > = {};
    for (const [group, methods] of HOST_DATA_METHODS) {
      const groupObj: Record<string, (...a: unknown[]) => Promise<unknown>> =
        {};
      for (const method of methods) {
        const qualified = `${group}.${method}`;
        groupObj[method] = (...args: unknown[]) =>
          callHost('data', qualified, args);
      }
      root[group] = groupObj;
    }
    return root as unknown as HostData;
  };

  const buildActiveSession = (
    message: Extract<HostToWorkerMessage, { kind: 'activate' }>
  ): ActiveGuestSession => {
    const scope = createWorkerScope();
    const declaredCapabilities = new Set<Capability>(
      message.declaredCapabilities
    );
    const granted = new Set<Capability>(message.grantedCapabilities);
    const declaredSettings = new Set<string>(
      message.declaredSettings.map((s) => s.key)
    );
    const settings = new Map<string, SettingValue>();
    for (const decl of message.declaredSettings) {
      settings.set(decl.key, structuredClone(decl.defaultValue));
    }
    for (const [key, val] of Object.entries(message.settings)) {
      if (declaredSettings.has(key)) {
        settings.set(key, structuredClone(val));
      }
    }
    const translations = message.translations ?? {};
    const permissionListeners = new Set<() => void>();
    const settingsListeners = new Set<(key: string) => void>();
    const topicListeners = new Map<
      string,
      Set<(event: HostEvent) => void | Promise<void>>
    >();
    const bulkActions = new Map<
      string,
      (ids: readonly string[]) => void | Promise<void>
    >();

    const context: ActivationContext = Object.freeze({
      packageId: message.context.packageId,
      version: message.context.version,
      profileId: message.context.profileId,
      installId: message.context.installId,
      locale: message.context.locale,
      signal: scope.signal,
    });

    const storage: Storage = {
      get: <T = unknown>(key: string) =>
        callHost<{ value: T; revision: number } | undefined>('storage', 'get', [
          key,
        ]),
      set: (key, value, opts) =>
        callHost<{ revision: number }>('storage', 'set', [key, value, opts]),
      delete: (key) => callHost<void>('storage', 'delete', [key]),
      list: (opts) => callHost<string[]>('storage', 'list', [opts]),
    };

    const settingsApi: Settings = {
      get: <T extends SettingValue = SettingValue>(key: string): T => {
        if (!declaredSettings.has(key)) {
          throw new WorkerExtensionError('host_unavailable');
        }
        return settings.get(key) as T;
      },
      set: async (key: string, value: SettingValue): Promise<void> => {
        if (scope.disposed()) throw new WorkerExtensionError('deactivated');
        if (!declaredSettings.has(key)) {
          throw new WorkerExtensionError('invalid_input');
        }
        await callHost<void>('settings', 'set', [key, value]);
        settings.set(key, structuredClone(value));
        for (const listener of [...settingsListeners]) listener(key);
      },
      onChange: (listener: (key: string) => void): Dispose => {
        settingsListeners.add(listener);
        return scope.add('settings.onChange', () => {
          settingsListeners.delete(listener);
        });
      },
    };

    const eventsApi: WorkerEventBus = {
      on: <Payload = Record<string, unknown>>(
        topic: string,
        listener: (event: HostEvent<Payload>) => void | Promise<void>
      ): Dispose => {
        let bucket = topicListeners.get(topic);
        if (!bucket) {
          bucket = new Set();
          topicListeners.set(topic, bucket);
        }
        const typedListener = listener as (
          event: HostEvent
        ) => void | Promise<void>;
        bucket.add(typedListener);
        return scope.add(`events.on:${topic}`, () => {
          const current = topicListeners.get(topic);
          if (!current) return;
          current.delete(typedListener);
          if (current.size === 0) topicListeners.delete(topic);
        });
      },
      listenerCount: (topic?: string): number => {
        if (topic !== undefined) return topicListeners.get(topic)?.size ?? 0;
        let total = 0;
        for (const bucket of topicListeners.values()) total += bucket.size;
        return total;
      },
    };

    const sendLog =
      (level: 'info' | 'warn' | 'error') =>
      (code: string, fields?: Record<string, string | number | boolean>) => {
        post({
          channel: SANDBOX_CHANNEL,
          kind: 'hostLog',
          level,
          code,
          ...(fields ? { fields } : {}),
        });
      };

    const host: WorkerHost = {
      context,
      scope,
      events: eventsApi,
      ui: {
        open: (contributionId, target) =>
          callHost<void>('ui', 'open', [contributionId, target]),
        openBeside: (target, beside) =>
          callHost<void>('ui', 'openBeside', [target, beside]),
        toast: (messageKey, values) => {
          swallowPromise(callHost<void>('ui', 'toast', [messageKey, values]));
        },
        t: (messageKey, values) => {
          const raw =
            translations[messageKey] ??
            `${message.context.namespace}.${messageKey}`;
          return interpolateTemplate(raw, values);
        },
      },
      data: buildHostData(),
      storage,
      permissions: {
        has: (capability) =>
          !scope.disposed() &&
          declaredCapabilities.has(capability) &&
          granted.has(capability),
        onChange: (listener) => {
          permissionListeners.add(listener);
          return scope.add('permissions.onChange', () => {
            permissionListeners.delete(listener);
          });
        },
      },
      settings: settingsApi,
      log: {
        info: sendLog('info'),
        warn: sendLog('warn'),
        error: sendLog('error'),
      },
    };

    return {
      host,
      scope,
      granted,
      settings,
      permissionListeners,
      settingsListeners,
      topicListeners,
      bulkActions,
    };
  };

  const allHandlerNames = (): string[] => {
    const names = new Set<string>([
      ...Object.keys(definition.handlers ?? {}),
      ...Object.keys(definition.commands ?? {}),
      ...Object.keys(definition.objectActions ?? {}),
      ...Object.keys(definition.transforms ?? {}),
      ...Object.keys(definition.views ?? {}),
      ...Object.keys(definition.events ?? {}),
      ...Object.keys(definition.composerSources ?? {}),
      ...Object.keys(definition.sidebarGroups ?? {}),
      ...Object.keys(definition.styleSlots ?? {}),
    ]);
    return [...names].sort();
  };

  const rejectAllPendingHostCalls = (code: CallErrorCode) => {
    for (const [, pending] of pendingHostCalls) {
      pending.reject(new WorkerExtensionError(code));
    }
    pendingHostCalls.clear();
  };

  const teardownSession = () => {
    for (const [, controller] of inboundControllers) {
      controller.abort();
    }
    inboundControllers.clear();
    rejectAllPendingHostCalls('deactivated');
    if (!active) return;
    active.scope.disposeAll();
    active.permissionListeners.clear();
    active.settingsListeners.clear();
    active.topicListeners.clear();
    active.bulkActions.clear();
    active = undefined;
  };

  const withRequestSignal = async <T>(
    requestId: string,
    work: (session: ActiveGuestSession, signal: AbortSignal) => T | Promise<T>
  ): Promise<void> => {
    const session = active;
    if (!session || session.scope.disposed()) {
      post({
        channel: SANDBOX_CHANNEL,
        kind: 'response',
        requestId,
        ok: false,
        error: { code: 'deactivated', message: 'Extension is not active' },
      });
      return;
    }
    const controller = new AbortController();
    const onScopeAbort = () => controller.abort();
    session.scope.signal.addEventListener('abort', onScopeAbort, {
      once: true,
    });
    inboundControllers.set(requestId, controller);
    try {
      const value = await work(session, controller.signal);
      if (controller.signal.aborted) return;
      post({
        channel: SANDBOX_CHANNEL,
        kind: 'response',
        requestId,
        ok: true,
        ...(value !== undefined ? { value } : {}),
      });
    } catch (error) {
      if (controller.signal.aborted) return;
      post({
        channel: SANDBOX_CHANNEL,
        kind: 'response',
        requestId,
        ok: false,
        error: serializeGuestError(error),
      });
    } finally {
      inboundControllers.delete(requestId);
      session.scope.signal.removeEventListener('abort', onScopeAbort);
    }
  };

  const invokeRenderView = async (
    session: ActiveGuestSession,
    handlerName: string,
    view: SandboxRenderViewRequest,
    signal: AbortSignal
  ): Promise<SandboxUiNode> => {
    const typed = definition.views?.[handlerName];
    let rawNode: unknown;
    if (typed) {
      rawNode = await typed(session.host, view, signal);
    } else {
      const generic = definition.handlers?.[handlerName] as
        | ((props: Record<string, unknown>) => unknown)
        | undefined;
      if (!generic) throw new WorkerExtensionError('not_found');
      if (view.surface === 'slot') {
        rawNode = await generic({
          host: session.host,
          slot: view.slot,
          props: view.slotProps,
          target: view.target,
        });
      } else if (view.surface === 'chatCard') {
        rawNode = await generic({
          host: session.host,
          callId: view.callId,
          result: view.result,
          target: view.target,
        });
      } else {
        rawNode = await generic({
          host: session.host,
          target: view.target,
        });
      }
    }
    const validated = validateSandboxUiNode(rawNode);
    if (!validated.ok) {
      throw new WorkerExtensionError(
        'invalid_input',
        undefined,
        validated.reason
      );
    }
    return validated.node;
  };

  const invokeSidebarGroup = async (
    session: ActiveGuestSession,
    handlerName: string,
    target: SidebarTarget,
    items: readonly ObjectRef[],
    signal: AbortSignal
  ): Promise<SandboxSidebarGroupResult> => {
    const fn =
      definition.sidebarGroups?.[handlerName] ??
      (definition.handlers?.[handlerName] as
        | WorkerSidebarGroupHandler
        | undefined);
    if (!fn) throw new WorkerExtensionError('not_found');
    const projection = await fn(session.host, { target, items }, signal);
    const bulkActions = projection.bulkActions?.map((action) => {
      session.bulkActions.set(`${handlerName}:${action.id}`, action.run);
      return {
        id: action.id,
        label: action.label,
        ...(action.destructive ? { destructive: true } : {}),
      };
    });
    return {
      groups: projection.groups,
      ...(bulkActions ? { bulkActions } : {}),
    };
  };

  const handleStateOrCallMessage = (message: HostToWorkerMessage): boolean => {
    if (message.kind === 'hostCallResult') {
      const pending = pendingHostCalls.get(message.callId);
      if (!pending) return true;
      pendingHostCalls.delete(message.callId);
      if (message.ok) {
        pending.resolve(message.value);
      } else {
        const code =
          message.error.code === 'handler_error'
            ? 'host_unavailable'
            : message.error.code;
        pending.reject(
          new WorkerExtensionError(
            code,
            message.error.capability,
            message.error.message
          )
        );
      }
      return true;
    }
    if (message.kind === 'abortCall') {
      inboundControllers.get(message.targetRequestId)?.abort();
      inboundControllers.delete(message.targetRequestId);
      return true;
    }
    if (message.kind === 'updateState') {
      if (!active) return true;
      if (message.grantedCapabilities) {
        active.granted.clear();
        for (const cap of message.grantedCapabilities) active.granted.add(cap);
        for (const listener of [...active.permissionListeners]) listener();
      }
      if (message.settings) {
        for (const [key, val] of Object.entries(message.settings)) {
          active.settings.set(key, structuredClone(val));
          for (const listener of [...active.settingsListeners]) listener(key);
        }
      }
      return true;
    }
    return false;
  };

  const handleLifecycleMessage = async (
    message: HostToWorkerMessage
  ): Promise<boolean> => {
    if (message.kind === 'init') {
      post({
        channel: SANDBOX_CHANNEL,
        kind: 'initResult',
        requestId: message.requestId,
        protocolVersion: SANDBOX_PROTOCOL_VERSION,
        handlerNames: allHandlerNames(),
        transformNames: Object.keys(definition.transforms ?? {}).sort(),
        viewActionNames: Object.keys(definition.viewActions ?? {}).sort(),
        hasActivate: typeof definition.activate === 'function',
        hasDeactivate: typeof definition.deactivate === 'function',
        hasDiagnose: typeof definition.diagnose === 'function',
      });
      return true;
    }
    if (message.kind === 'activate') {
      teardownSession();
      const session = buildActiveSession(message);
      active = session;
      try {
        await definition.activate?.(session.host);
        post({
          channel: SANDBOX_CHANNEL,
          kind: 'response',
          requestId: message.requestId,
          ok: true,
        });
      } catch (error) {
        teardownSession();
        post({
          channel: SANDBOX_CHANNEL,
          kind: 'response',
          requestId: message.requestId,
          ok: false,
          error: serializeGuestError(error),
        });
      }
      return true;
    }
    if (message.kind === 'deactivate') {
      const session = active;
      if (!session) {
        post({
          channel: SANDBOX_CHANNEL,
          kind: 'response',
          requestId: message.requestId,
          ok: true,
        });
        return true;
      }
      try {
        await definition.deactivate?.(session.host);
        post({
          channel: SANDBOX_CHANNEL,
          kind: 'response',
          requestId: message.requestId,
          ok: true,
        });
      } catch (error) {
        post({
          channel: SANDBOX_CHANNEL,
          kind: 'response',
          requestId: message.requestId,
          ok: false,
          error: serializeGuestError(error),
        });
      } finally {
        teardownSession();
      }
      return true;
    }
    return false;
  };

  const handleDispatchMessage = async (
    message: HostToWorkerMessage
  ): Promise<void> => {
    switch (message.kind) {
      case 'runCommand':
        await withRequestSignal(message.requestId, async (session, signal) => {
          const fn =
            definition.commands?.[message.handlerName] ??
            (definition.handlers?.[message.handlerName] as
              | WorkerCommandHandler
              | undefined);
          if (!fn) throw new WorkerExtensionError('not_found');
          await fn(session.host, signal);
        });
        return;
      case 'runObjectAction':
        await withRequestSignal(message.requestId, async (session, signal) => {
          const fn =
            definition.objectActions?.[message.handlerName] ??
            (definition.handlers?.[message.handlerName] as
              | WorkerObjectActionHandler
              | undefined);
          if (!fn) throw new WorkerExtensionError('not_found');
          await fn(session.host, [...message.objects], signal);
        });
        return;
      case 'runTransform':
        await withRequestSignal(message.requestId, async (session, signal) => {
          const fn =
            definition.transforms?.[message.handlerName] ??
            (definition.handlers?.[message.handlerName] as
              | WorkerTransformHandler
              | undefined);
          if (!fn) throw new WorkerExtensionError('not_found');
          return fn(session.host, message.input, signal);
        });
        return;
      case 'renderSlotView':
        await withRequestSignal(message.requestId, (session, signal) =>
          invokeRenderView(session, message.handlerName, message.view, signal)
        );
        return;
      case 'runViewAction':
        await withRequestSignal(message.requestId, async (session, signal) => {
          const fn =
            definition.viewActions?.[message.action.actionId] ??
            definition.viewActions?.[message.handlerName];
          if (!fn) throw new WorkerExtensionError('not_found');
          await fn(session.host, message.action, signal);
        });
        return;
      case 'emitEvent':
        await withRequestSignal(message.requestId, async (session, signal) => {
          if (message.handlerName) {
            const fn =
              definition.events?.[message.handlerName] ??
              (definition.handlers?.[message.handlerName] as
                | WorkerEventHandler
                | undefined);
            if (fn) await fn(session.host, message.event, signal);
          }
          const listeners = session.topicListeners.get(message.event.name);
          if (!listeners) return;
          for (const listener of [...listeners]) {
            await listener(message.event);
          }
        });
        return;
      case 'runComposerSource':
        await withRequestSignal(message.requestId, async (session, signal) => {
          const fn =
            definition.composerSources?.[message.handlerName] ??
            (definition.handlers?.[message.handlerName] as
              | WorkerComposerSourceHandler
              | undefined);
          if (!fn) throw new WorkerExtensionError('not_found');
          return fn(session.host, message.request, signal);
        });
        return;
      case 'runSidebarGroup':
        await withRequestSignal(message.requestId, (session, signal) =>
          invokeSidebarGroup(
            session,
            message.handlerName,
            message.target,
            message.items,
            signal
          )
        );
        return;
      case 'runSidebarBulkAction':
        await withRequestSignal(message.requestId, async (session) => {
          const fn = session.bulkActions.get(
            `${message.handlerName}:${message.actionId}`
          );
          if (!fn) throw new WorkerExtensionError('not_found');
          await fn(message.itemIds);
        });
        return;
      case 'runStyleSlot':
        await withRequestSignal(message.requestId, async (session, signal) => {
          const fn =
            definition.styleSlots?.[message.handlerName] ??
            (definition.handlers?.[message.handlerName] as
              | WorkerStyleSlotHandler
              | undefined);
          if (!fn) throw new WorkerExtensionError('not_found');
          return fn(session.host, { slot: message.slot }, signal);
        });
        return;
      case 'diagnose':
        await withRequestSignal(message.requestId, async (session) =>
          definition.diagnose ? definition.diagnose(session.host) : []
        );
        return;
      default:
        return;
    }
  };

  const handleInbound = async (raw: unknown): Promise<void> => {
    if (closed || !isHostToWorkerMessage(raw)) return;
    if (handleStateOrCallMessage(raw)) return;
    if (await handleLifecycleMessage(raw)) return;
    await handleDispatchMessage(raw);
  };

  const listener = (event: MessageEvent<unknown>) => {
    void handleInbound(event.data);
  };

  endpoint.addEventListener('message', listener);
  endpoint.start?.();

  const dispose: Dispose = () => {
    if (closed) return;
    closed = true;
    endpoint.removeEventListener('message', listener);
    teardownSession();
    endpoint.close?.();
  };

  return Object.assign(dispose, {
    dispose,
    activeDisposers: () => active?.scope.size() ?? 0,
    eventListeners: () => active?.host.events.listenerCount() ?? 0,
  });
}
