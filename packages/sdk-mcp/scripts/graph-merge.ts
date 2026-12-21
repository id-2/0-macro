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
    const index = (key: string, hash: string) => {
      for (const target of readDefinition(hash).calls) {
        const parents = callers.get(target) ?? new Set<string>();
        parents.add(key);
        callers.set(target, parents);
      }
    };
    for (const [key, hash] of old) index(key, hash);
    for (const [key, hash] of next) if (old.get(key) !== hash) index(key, hash);
    for (const key of changed)
      for (const caller of callers.get(key) ?? []) changed.add(caller);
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
