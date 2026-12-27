/**
 * How far a permission reaches, so the surface can put the weightier ones
 * first and mark them. A capability this build doesn't know is `unknown`, which
 * counts as weighty: the surface never plays down what it can't explain.
 */
export type PermissionReach =
  | 'computer'
  | 'outside'
  | 'change'
  | 'read'
  | 'unknown';

const REACH: Record<string, PermissionReach> = {
  'tasks.read': 'read',
  'tasks.write': 'change',
  'projects.read': 'read',
  'sessions.read': 'read',
  'sessions.write': 'change',
  'sessions.start': 'change',
  'sessions.link': 'change',
  'sessions.share': 'change',
  'messages.write': 'change',
  'messages.read': 'read',
  'model.call': 'change',
  'usage.read': 'read',
  'documents.read': 'read',
  'documents.write': 'change',
  'memory.read': 'read',
  'memory.write': 'change',
  'attachments.read': 'read',
  'runtimes.read': 'read',
  'files.read': 'computer',
  'files.write': 'computer',
  'process.launch': 'computer',
  'computer.control': 'computer',
  'network.connect': 'outside',
  'network.publish': 'outside',
  'connections.use': 'outside',
  'connections.manage': 'outside',
  'secrets.use': 'outside',
  'dictation.transcribe': 'outside',
  'catalog.propose': 'change',
  'ui.split': 'read',
  'profile.read': 'read',
  'profile.write': 'change',
  'agents.delegate': 'change',
  'journal.read': 'read',
};

const ORDER: PermissionReach[] = [
  'unknown',
  'computer',
  'outside',
  'change',
  'read',
];

export function permissionReach(capability: string): PermissionReach {
  return REACH[capability] ?? 'unknown';
}

/** Weightiest first; the declared order holds within one reach. */
export function byReach<T>(
  rows: readonly T[],
  capabilityOf: (row: T) => string
): T[] {
  const rank = (row: T) => ORDER.indexOf(permissionReach(capabilityOf(row)));
  return [...rows].sort((a, b) => rank(a) - rank(b));
}

export const SCOPE_KINDS = [
  'team',
  'project',
  'entities',
  'hosts',
  'pathPrefix',
  'machine',
  'machineTool',
  'connection',
  'secretOperation',
  'curatorQueue',
] as const;
export type ScopeKind = (typeof SCOPE_KINDS)[number];

export type PermissionScopeView = {
  /** Undefined when this build can't name the scope. */
  kind: ScopeKind | undefined;
  /** What the scope names itself: hosts, a tool, a path. */
  names: string[];
};

function isScopeKind(value: unknown): value is ScopeKind {
  return SCOPE_KINDS.some((kind) => kind === value);
}

function strings(value: unknown): string[] {
  const list = Array.isArray(value) ? value : [value];
  return list.filter(
    (item): item is string => typeof item === 'string' && item !== ''
  );
}

function parseObject(scope: string): Record<string, unknown> | undefined {
  if (!scope.startsWith('{')) return undefined;
  try {
    const value: unknown = JSON.parse(scope);
    return typeof value === 'object' && value !== null
      ? Object.fromEntries(Object.entries(value))
      : undefined;
  } catch {
    return undefined;
  }
}

/**
 * Reads a scope as the service sends it: a bare kind (`team`) from a manifest,
 * or the granted scope as JSON (`{"kind":"team","id":"…"}`). `declared` names
 * what the manifest asked for when the scope itself doesn't.
 */
export function readScope(
  scope: string,
  declared: readonly string[] = []
): PermissionScopeView {
  const object = parseObject(scope);
  const kind = object ? object.kind : scope;
  const own = object
    ? [
        ...strings(object.patterns),
        ...strings(object.hosts),
        ...strings(object.allowedHosts),
        ...strings(object.tool),
        ...strings(object.prefix),
        ...strings(object.path),
      ]
    : [];
  return {
    kind: isScopeKind(kind) ? kind : undefined,
    names: own.length > 0 ? own : [...declared],
  };
}
