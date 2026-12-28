import type { GraphDefinition, GraphSnapshot } from './graph-store';

type ReadDefinition = (hash: string) => Pick<GraphDefinition, 'calls'>;
type Scope = 'operation' | 'definition';

type Conflict =
  | {
      kind: 'diverged';
      scope: Scope;
      key: string;
      base: string | null;
      left: string | null;
      right: string | null;
    }
  | { kind: 'missing'; scope: Scope; key: string; target: string };

// Definitions and operation names are independent namespaces. An alias
// can be added without copying its target or rewriting existing callers.
function mergeEntries(
  scope: Scope,
  base: Record<string, string>,
  left: Record<string, string>,
  right: Record<string, string>,
  conflicts: Conflict[]
) {
  const original = new Map(Object.entries(base));
  const ours = new Map(Object.entries(left));
  const theirs = new Map(Object.entries(right));
  const keys = new Set([...original.keys(), ...ours.keys(), ...theirs.keys()]);
  const entries = new Map<string, string>();
  for (const key of [...keys].sort()) {
    const b = original.get(key);
    const l = ours.get(key);
    const r = theirs.get(key);
    if (l !== r && l !== b && r !== b) {
      conflicts.push({
        kind: 'diverged',
        scope,
        key,
        base: b ?? null,
        left: l ?? null,
        right: r ?? null,
      });
      continue;
    }
    const value = l === b ? r : l;
    if (value !== undefined) entries.set(key, value);
  }
  return Object.fromEntries(entries);
}

/**
 * Merge immutable records. Reject dangling edges even when each input
 * snapshot was complete in isolation.
 */
export function mergeGraphs(
  base: GraphSnapshot,
  left: GraphSnapshot,
  right: GraphSnapshot,
  readDefinition: ReadDefinition
): { merged: GraphSnapshot | null; conflicts: Conflict[] } {
  const conflicts: Conflict[] = [];
  const operations = mergeEntries(
    'operation',
    base.operations,
    left.operations,
    right.operations,
    conflicts
  );
  const definitions = mergeEntries(
    'definition',
    base.definitions,
    left.definitions,
    right.definitions,
    conflicts
  );
  // Unresolved choices have no value yet. Do not report them as deletions.
  if (conflicts.length) return { merged: null, conflicts };

  for (const [key, target] of Object.entries(operations)) {
    if (!Object.hasOwn(definitions, target))
      conflicts.push({ kind: 'missing', scope: 'operation', key, target });
  }
  for (const [key, hash] of Object.entries(definitions)) {
    for (const target of readDefinition(hash).calls) {
      if (!Object.hasOwn(definitions, target))
        conflicts.push({ kind: 'missing', scope: 'definition', key, target });
    }
  }
  if (conflicts.length) return { merged: null, conflicts };
  return { merged: { version: 1, operations, definitions }, conflicts };
}

function indexCallers(
  callers: Map<string, Set<string>>,
  key: string,
  calls: readonly string[]
) {
  for (const target of calls) {
    const parents = callers.get(target) ?? new Set<string>();
    parents.add(key);
    callers.set(target, parents);
  }
}

/** Breadth-first traversal: retain one deterministic shortest path to a seed. */
function reversePaths(
  callers: Map<string, Set<string>>,
  seeds: Iterable<string>
) {
  const paths = new Map<string, string | null>();
  for (const seed of [...seeds].sort()) paths.set(seed, null);
  for (const key of paths.keys()) {
    for (const caller of [...(callers.get(key) ?? [])].sort()) {
      if (!paths.has(caller)) paths.set(caller, key);
    }
  }
  return paths;
}

export type TraceSelector = 'route' | 'operation' | 'definition';

/** Trace static call edges back from an exact route or definition. No execution. */
export function traceImpact(
  graph: GraphSnapshot,
  kind: TraceSelector,
  value: string,
  readDefinition: (hash: string) => GraphDefinition
) {
  const records = new Map<string, GraphDefinition>();
  const objects = new Map<string, GraphDefinition>();
  const callers = new Map<string, Set<string>>();
  for (const [key, hash] of Object.entries(graph.definitions)) {
    const record = objects.get(hash) ?? readDefinition(hash);
    objects.set(hash, record);
    records.set(key, record);
    indexCallers(callers, key, record.calls);
  }
  for (const key of [...callers.keys(), ...Object.values(graph.operations)]) {
    if (!records.has(key)) throw new Error('Missing dependency ' + key);
  }

  const matches: string[] = [];
  if (kind === 'route') {
    for (const [key, record] of records)
      if (record.routes.includes(value)) matches.push(key);
  } else if (kind === 'operation') {
    const key = graph.operations[value];
    if (Object.hasOwn(graph.operations, value) && key) matches.push(key);
  } else if (records.has(value)) {
    matches.push(value);
  }
  const paths = reversePaths(callers, matches);
  function chain(key: string) {
    const result = [key];
    for (let next = paths.get(key); next != null; next = paths.get(next))
      result.push(next);
    return result;
  }

  const affectedDefinitions = [...paths.keys()]
    .filter((key) => records.get(key)?.form !== 'test')
    .sort();
  const operations = Object.entries(graph.operations)
    .filter(([, key]) => paths.has(key))
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([name, key]) => ({ name, chain: chain(key) }));
  const tests = [...paths.keys()]
    .filter((key) => records.get(key)?.form === 'test')
    .sort()
    .map((file) => ({ file, chain: chain(file) }));
  const boundaryDefinitions = affectedDefinitions.filter(
    (key) => records.get(key)?.boundaries.length
  );
  return {
    selector: { kind, value },
    coverage: 'partial' as const,
    status: matches.length ? 'matched' : 'not-indexed',
    matches: matches.sort(),
    affectedDefinitions,
    operations,
    tests,
    boundaryDefinitions,
  };
}

/**
 * Follow reverse edges from changed definitions through both snapshots.
 * Set iteration visits each caller at most once, including recursive groups.
 */
export function impact(
  before: GraphSnapshot,
  after: GraphSnapshot,
  readDefinition: ReadDefinition
) {
  const old = new Map(Object.entries(before.definitions));
  const next = new Map(Object.entries(after.definitions));
  const changed = new Set<string>();
  for (const [key, hash] of old) if (next.get(key) !== hash) changed.add(key);
  for (const key of next.keys()) if (!old.has(key)) changed.add(key);

  if (changed.size) {
    const callers = new Map<string, Set<string>>();
    for (const [key, hash] of old)
      indexCallers(callers, key, readDefinition(hash).calls);
    for (const [key, hash] of next)
      if (old.get(key) !== hash)
        indexCallers(callers, key, readDefinition(hash).calls);
    for (const key of reversePaths(callers, changed).keys()) changed.add(key);
  }

  const previous = new Map(Object.entries(before.operations));
  const current = new Map(Object.entries(after.operations));
  const affected = new Set<string>();
  for (const [name, key] of previous) {
    if (current.get(name) !== key || changed.has(key)) affected.add(name);
  }
  for (const name of current.keys())
    if (!previous.has(name)) affected.add(name);
  return { operations: [...affected].sort(), definitions: [...changed].sort() };
}

export function affectedOperations(
  before: GraphSnapshot,
  after: GraphSnapshot,
  readDefinition: ReadDefinition
) {
  return impact(before, after, readDefinition).operations;
}
