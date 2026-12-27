/**
 * Web side of the permission broker for `Host.data` and `Host.storage`
 * (contract 8, 10.1, 16). The host checks every call before a request leaves
 * the tab: the capability must be declared in the manifest and granted in the
 * effective set, and the activation must still be live. The server checks
 * again; this check only makes sure a refused call never reaches the network.
 *
 * Identity is bound here. The profile, package and install of a request come
 * from the activation context the host built, never from package arguments:
 * paths are built from the context, and an argument object that names
 * `profileId`, `packageId` or `installId` is refused with `invalid_input`.
 */
import type {
  ActivationContext,
  AttachmentPayload,
  Capability,
  ConnectionSummary,
  CuratorDraftRecord,
  DocumentSnapshot,
  HostData,
  MemoryEntry,
  ProjectedJournalEntry,
  RuntimeStatusView,
  SecretHttpResponse,
  SessionPlan,
  SessionSearchResponse,
  SessionShareMode,
  SessionSnapshot,
  Storage,
  TaskSnapshot,
} from '@rox-one/extension-sdk';
import { HostCallError } from './host-call-error';

/** One HTTP request the broker sends. `service` picks the base URL. */
export type BrokerRequest = {
  service: 'extensions' | 'agent-harness';
  method: 'GET' | 'POST' | 'PUT' | 'DELETE';
  /** Path below the service base, every segment already encoded. */
  path: string;
  body?: unknown;
  signal: AbortSignal;
};

export type BrokerResponse = { status: number; body: unknown };

/** The only way the broker reaches a server. Production wraps `fetchWithToken`. */
export type BrokerTransport = {
  send(request: BrokerRequest): Promise<BrokerResponse>;
};

/** Every typed host call, `<group>.<method>`, and its baseline broker capability. */
export const DATA_CAPABILITIES = {
  'tasks.get': 'tasks.read',
  'tasks.list': 'tasks.read',
  'tasks.update': 'tasks.write',
  'sessions.get': 'sessions.read',
  'sessions.list': 'sessions.read',
  'sessions.plan': 'sessions.read',
  'sessions.journal': 'sessions.read',
  'sessions.search': 'sessions.read',
  'sessions.start': 'sessions.start',
  'sessions.fork': 'sessions.start',
  'sessions.import': 'sessions.start',
  'sessions.submit': 'sessions.write',
  'sessions.rename': 'sessions.write',
  'sessions.setTask': 'tasks.write',
  'sessions.share': 'sessions.share',
  'sessions.revokeShare': 'sessions.share',
  'sessions.cost': 'usage.read',
  'documents.read': 'documents.read',
  'documents.write': 'documents.write',
  'memory.read': 'memory.read',
  'memory.write': 'memory.write',
  'attachments.read': 'attachments.read',
  'runtimes.status': 'runtimes.read',
  'connections.call': 'connections.use',
  'connections.manage': 'connections.manage',
  'network.connect': 'network.connect',
  'secrets.use': 'secrets.use',
  'curator.proposeDraft': 'catalog.propose',
  'dictation.transcribe': 'dictation.transcribe',
  'messages.post': 'messages.write',
  'model.complete': 'model.call',
} as const satisfies Record<string, Capability>;

export type DataMethod = keyof typeof DATA_CAPABILITIES;

/** Storage limits of contract 7: a key of 256 characters, a value of 256 KiB. */
export const STORAGE_KEY_MAX = 256;
export const STORAGE_VALUE_MAX_BYTES = 256 * 1024;

const IDENTITY_FIELDS = ['profileId', 'packageId', 'installId'] as const;

/** Storage and settings are local host rights, never SDK manifest grants. */
type LocalRight = 'storage.read' | 'storage.write' | 'settings.write';
type Right = Capability | LocalRight;

const DATA_RIGHTS = new Set<string>([
  ...Object.values(DATA_CAPABILITIES),
  'sessions.link',
]);

/** Only the selected Host.data methods grant access, never additionalMethods. */
type MethodPolicy = {
  capabilities: readonly string[];
  methods: readonly string[];
};

/** Trusted host lookup, re-read for each call. A missing entry denies access. */
export type PackagePolicy = (
  identity: Pick<ActivationContext, 'profileId' | 'packageId' | 'installId'>
) => ReadonlySet<Right> | MethodPolicy | undefined;

/** What the broker needs to know about one activation. */
export type BrokerScope = {
  context: ActivationContext;
  packagePolicy?: PackagePolicy;
  /** Capabilities the manifest declares. */
  declared: ReadonlySet<Capability>;
  /** Capabilities the effective set grants now. */
  granted: () => ReadonlySet<Capability>;
};

function isDataMethod(name: unknown): name is DataMethod {
  return typeof name === 'string' && Object.hasOwn(DATA_CAPABILITIES, name);
}

function policyRights(method: DataMethod): [Capability, ...Capability[]] {
  const rights: [Capability, ...Capability[]] = [DATA_CAPABILITIES[method]];
  if (method === 'sessions.fork') rights.push('sessions.read');
  if (method === 'sessions.setTask') rights.push('sessions.link');
  return rights;
}

function readMethodPolicy(policy: MethodPolicy | ReadonlySet<Right>):
  | {
      capabilities: readonly string[];
      methods: readonly DataMethod[];
    }
  | undefined {
  if (
    !('methods' in policy && 'capabilities' in policy) ||
    !Object.hasOwn(policy, 'methods') ||
    !Object.hasOwn(policy, 'capabilities')
  )
    return;
  const { capabilities, methods } = policy;
  if (!Array.isArray(capabilities) || !Array.isArray(methods)) return;
  for (const name of capabilities) if (!DATA_RIGHTS.has(name)) return;
  const permitted: DataMethod[] = [];
  for (const name of methods) {
    if (!isDataMethod(name)) return;
    permitted.push(name);
  }
  return { capabilities, methods: permitted };
}

// Resolve once per call so compound operations cannot combine rights from
// two different revisions. A configured resolver with no entry denies all.
function deniedByPolicy<T extends Right>(
  scope: BrokerScope,
  rights: [T, ...T[]],
  method?: DataMethod | 'permissions.has'
): T | undefined {
  if (scope.packagePolicy === undefined) return undefined;
  try {
    const { profileId, packageId, installId } = scope.context;
    const policy = scope.packagePolicy({ profileId, packageId, installId });
    if (!policy) return rights[0];
    if (!('methods' in policy) && !('capabilities' in policy))
      return rights.find((right) => policy.has(right) !== true);
    // Storage, settings, UI and card answers are outside Host.data, even
    // when a card answer happens to share sessions.write with a data call.
    if (!method) return rights[0];
    const profile = readMethodPolicy(policy);
    if (!profile) return rights[0];
    if (method === 'permissions.has') {
      return rights.find(
        (right) =>
          !profile.capabilities.includes(right) ||
          !profile.methods.some((permitted) =>
            policyRights(permitted).some((used) => used === right)
          )
      );
    }
    if (!profile.methods.includes(method)) return rights[0];
    return rights.find((right) => !profile.capabilities.includes(right));
  } catch {
    return rights[0];
  }
}

export function authorizeLocal(scope: BrokerScope, right: LocalRight) {
  if (scope.context.signal.aborted) throw new HostCallError('deactivated');
  const denied = deniedByPolicy(scope, [right]);
  if (scope.context.signal.aborted) throw new HostCallError('deactivated');
  if (denied) throw new HostCallError('permission_denied');
}

export function hasCapability(scope: BrokerScope, capability: Capability) {
  return (
    (scope.packagePolicy === undefined || !scope.context.signal.aborted) &&
    scope.declared.has(capability) &&
    scope.granted().has(capability) &&
    !deniedByPolicy(scope, [capability], 'permissions.has') &&
    (scope.packagePolicy === undefined || !scope.context.signal.aborted)
  );
}

/** Additional policy restrictions never substitute for a declaration or grant. */
export function authorize(scope: BrokerScope, capability: Capability): void {
  authorizeCall(scope, [capability]);
}

function authorizeCall(
  scope: BrokerScope,
  rights: [Capability, ...Capability[]],
  method?: DataMethod
): void {
  if (scope.context.signal.aborted) throw new HostCallError('deactivated');
  const granted = scope.granted();
  const denied =
    rights.find((right) => !scope.declared.has(right) || !granted.has(right)) ??
    deniedByPolicy(scope, rights, method);
  if (scope.context.signal.aborted) throw new HostCallError('deactivated');
  if (denied) throw new HostCallError('permission_denied', denied);
}

function authorizeData(scope: BrokerScope, method: DataMethod) {
  const rights: [Capability, ...Capability[]] = scope.packagePolicy
    ? policyRights(method)
    : [DATA_CAPABILITIES[method]];
  authorizeCall(scope, rights, method);
}

function refuseIdentityArguments(args: readonly unknown[]): void {
  for (const arg of args) {
    if (typeof arg !== 'object' || arg === null) continue;
    if (IDENTITY_FIELDS.some((field) => field in arg)) {
      throw new HostCallError('invalid_input');
    }
  }
}

const seg = (value: string) => encodeURIComponent(value);

/** `/extensions/profiles/{profile}/packages/{package}`: the (profile_id, package_id) key. */
export function packagePath(context: ActivationContext): string {
  return `/profiles/${seg(context.profileId)}/packages/${seg(context.packageId)}`;
}

/**
 * The body's `code` (contract 6.6, such as `too_late`) wins over the status;
 * a failure without one maps by status, else `host_unavailable`.
 */
export function errorFrom(response: BrokerResponse): HostCallError {
  const body = response.body as { code?: unknown; capability?: unknown } | null;
  const capability =
    typeof body?.capability === 'string'
      ? (body.capability as Capability)
      : undefined;
  if (typeof body?.code === 'string')
    return new HostCallError(body.code, capability);
  const byStatus: Record<number, HostCallError['code']> = {
    400: 'invalid_input',
    403: 'forbidden',
    404: 'not_found',
    409: 'invalid_input',
    422: 'invalid_input',
    429: 'quota_exceeded',
  };
  return new HostCallError(
    byStatus[response.status] ?? 'host_unavailable',
    capability
  );
}

async function send(
  transport: BrokerTransport,
  request: BrokerRequest
): Promise<unknown> {
  let response: BrokerResponse;
  try {
    response = await transport.send(request);
  } catch (error) {
    if (request.signal.aborted) throw new HostCallError('deactivated');
    if (error instanceof HostCallError) throw error;
    throw new HostCallError('host_unavailable');
  }
  if (response.status >= 200 && response.status < 300) return response.body;
  throw errorFrom(response);
}

/** `Host.data` for one activation. */
export function createBrokeredData(
  scope: BrokerScope,
  transport: BrokerTransport
): HostData {
  const { context } = scope;
  const call = async <T>(method: DataMethod, args: unknown[]): Promise<T> => {
    authorizeData(scope, method);
    refuseIdentityArguments(args);
    const body = await send(transport, {
      service: 'extensions',
      method: 'POST',
      path: `${packagePath(context)}/calls`,
      body: { installId: context.installId, method, args },
      signal: context.signal,
    });
    return (body as { value: T }).value;
  };

  const setTask = async (request: {
    sessionId: string;
    taskId: string | null;
  }) => {
    authorizeData(scope, 'sessions.setTask');
    refuseIdentityArguments([request]);
    // The base agent-harness route links only (`LinkTaskRequest.task_id` is required);
    // unlink (`taskId: null`) routes through the extensions broker `/calls` endpoint.
    if (request.taskId === null) {
      await send(transport, {
        service: 'extensions',
        method: 'POST',
        path: `${packagePath(context)}/calls`,
        body: {
          installId: context.installId,
          method: 'sessions.setTask',
          args: [request],
        },
        signal: context.signal,
      });
      return;
    }
    await send(transport, {
      service: 'agent-harness',
      method: 'PUT',
      path: `/agent-sessions/${seg(request.sessionId)}/task`,
      body: { taskId: request.taskId },
      signal: context.signal,
    });
  };

  return {
    tasks: {
      get: (taskId) => call<TaskSnapshot>('tasks.get', [taskId]),
      list: (filter) =>
        call<TaskSnapshot[]>('tasks.list', filter ? [filter] : []),
      update: (taskId, change) =>
        call<TaskSnapshot>('tasks.update', [taskId, change]),
    },
    sessions: {
      get: (sessionId) => call<SessionSnapshot>('sessions.get', [sessionId]),
      list: (filter) =>
        call<SessionSnapshot[]>('sessions.list', filter ? [filter] : []),
      plan: (sessionId) => call<SessionPlan>('sessions.plan', [sessionId]),
      journal: (sessionId, options) =>
        call<ProjectedJournalEntry[]>(
          'sessions.journal',
          options ? [sessionId, options] : [sessionId]
        ),
      search: (request) =>
        call<SessionSearchResponse>('sessions.search', [request]),
      start: (request) => call<SessionSnapshot>('sessions.start', [request]),
      fork: (request) =>
        call<{
          sessionId: string;
          actingSessionId: string;
          copiedTurns: number;
        }>('sessions.fork', [request]),
      import: (request) =>
        call<{ sessionId: string; importedTurns: number }>('sessions.import', [
          request,
        ]),
      submit: (request) => call<void>('sessions.submit', [request]),
      rename: (request) => call<void>('sessions.rename', [request]),
      setTask,
      share: (request) =>
        call<{
          sessionId: string;
          granteeUserId: string;
          mode: SessionShareMode;
        }>('sessions.share', [request]),
      revokeShare: (request) =>
        call<boolean>('sessions.revokeShare', [request]),
      cost: (sessionId, options) =>
        call<{ total: number; currency: string; rows: number }>(
          'sessions.cost',
          options ? [sessionId, options] : [sessionId]
        ),
    },
    documents: {
      read: (documentId) =>
        call<DocumentSnapshot>('documents.read', [documentId]),
      write: (request) => call<DocumentSnapshot>('documents.write', [request]),
    },
    memory: {
      read: (projectId, query) =>
        call<MemoryEntry[]>(
          'memory.read',
          query !== undefined ? [projectId, query] : [projectId]
        ),
      write: (request) => call<MemoryEntry>('memory.write', [request]),
    },
    attachments: {
      read: (attachmentId, options) =>
        call<AttachmentPayload>(
          'attachments.read',
          options ? [attachmentId, options] : [attachmentId]
        ),
    },
    runtimes: {
      status: (teamId) =>
        call<RuntimeStatusView[]>('runtimes.status', [teamId]),
    },
    connections: {
      call: (request) => call<unknown>('connections.call', [request]),
      manage: (action) =>
        call<ConnectionSummary>('connections.manage', [action]),
    },
    network: {
      connect: (request) =>
        call<{
          status: number;
          headers: Readonly<Record<string, string>>;
          body: string;
        }>('network.connect', [request]),
    },
    secrets: {
      use: (request) => call<SecretHttpResponse>('secrets.use', [request]),
    },
    curator: {
      proposeDraft: (request) =>
        call<{ drafts: readonly CuratorDraftRecord[]; published: false }>(
          'curator.proposeDraft',
          [request]
        ),
    },
    dictation: {
      transcribe: (request) =>
        call<{ text: string; language: string; durationMs: number }>(
          'dictation.transcribe',
          [request]
        ),
    },
    messages: {
      post: (request) =>
        call<{ messageId: string }>('messages.post', [request]),
    },
    model: {
      complete: (request) =>
        call<{ text: string }>('model.complete', [request]),
    },
  };
}

function checkKey(key: string): void {
  if (key.length === 0 || key.length > STORAGE_KEY_MAX)
    throw new HostCallError('invalid_input');
}

function byteLength(value: unknown): number {
  const text = JSON.stringify(value);
  if (text === undefined) throw new HostCallError('invalid_input');
  return new TextEncoder().encode(text).length;
}

/**
 * `Host.storage` for one activation: package data of (profile, package). It
 * needs no manifest capability (contract 5). A host can narrow local rights.
 */
export function createBrokeredStorage(
  scope: BrokerScope,
  transport: BrokerTransport
): Storage {
  const { context } = scope;
  const base = `${packagePath(context)}/storage`;
  const install = `install=${seg(context.installId)}`;
  return {
    get: async <T = unknown>(key: string) => {
      authorizeLocal(scope, 'storage.read');
      checkKey(key);
      try {
        const body = await send(transport, {
          service: 'extensions',
          method: 'GET',
          path: `${base}/${seg(key)}?${install}`,
          signal: context.signal,
        });
        return body as { value: T; revision: number };
      } catch (error) {
        if (error instanceof HostCallError && error.code === 'not_found')
          return undefined;
        throw error;
      }
    },
    set: async (key, value, options) => {
      authorizeLocal(scope, 'storage.write');
      checkKey(key);
      if (byteLength(value) > STORAGE_VALUE_MAX_BYTES)
        throw new HostCallError('quota_exceeded');
      const body = await send(transport, {
        service: 'extensions',
        method: 'PUT',
        path: `${base}/${seg(key)}?${install}`,
        body: { value, ifRevision: options?.ifRevision },
        signal: context.signal,
      });
      return body as { revision: number };
    },
    delete: async (key) => {
      authorizeLocal(scope, 'storage.write');
      checkKey(key);
      await send(transport, {
        service: 'extensions',
        method: 'DELETE',
        path: `${base}/${seg(key)}?${install}`,
        signal: context.signal,
      });
    },
    list: async (options) => {
      authorizeLocal(scope, 'storage.read');
      const query = [install];
      if (options?.prefix !== undefined)
        query.push(`prefix=${seg(options.prefix)}`);
      if (options?.limit !== undefined)
        query.push(`limit=${Math.max(0, Math.floor(options.limit))}`);
      const body = await send(transport, {
        service: 'extensions',
        method: 'GET',
        path: `${base}?${query.join('&')}`,
        signal: context.signal,
      });
      return (body as { keys: string[] }).keys;
    },
  };
}

/** Persists one declared setting value through the extensions broker route. */
export async function saveBrokeredSetting(
  scope: BrokerScope,
  transport: BrokerTransport,
  key: string,
  value: unknown
): Promise<void> {
  authorizeLocal(scope, 'settings.write');
  checkKey(key);
  if (byteLength(value) > STORAGE_VALUE_MAX_BYTES)
    throw new HostCallError('quota_exceeded');
  await send(transport, {
    service: 'extensions',
    method: 'PUT',
    path: `${packagePath(scope.context)}/settings/${seg(key)}?install=${seg(scope.context.installId)}`,
    body: { value },
    signal: scope.context.signal,
  });
}

/**
 * Posts one validated card answer as a single `AgentAction::Prompt` with the
 * host marker (`Card <cardId> answered: <canonical JSON>`) and deterministic
 * `actionId` UUIDv5(sessionId, turn, cardId) (contract section 11).
 */
export async function postBrokeredCardAnswer(
  scope: BrokerScope,
  transport: BrokerTransport,
  request: { sessionId: string; actionId: string; prompt: string }
): Promise<void> {
  authorize(scope, 'sessions.write');
  await send(transport, {
    service: 'agent-harness',
    method: 'POST',
    path: `/agent-sessions/${seg(request.sessionId)}/control`,
    body: {
      type: 'prompt',
      actionId: request.actionId,
      prompt: request.prompt,
    },
    signal: scope.context.signal,
  });
}

/** Bundle of brokered `Host.data` and `Host.storage` for one activation. */
export type PackageBroker = {
  data: HostData;
  storage: Storage;
};

export function createPackageBroker(
  scope: BrokerScope,
  transport: BrokerTransport
): PackageBroker {
  return {
    data: createBrokeredData(scope, transport),
    storage: createBrokeredStorage(scope, transport),
  };
}
