import type { SdkVerb } from '../../sdk/src/utils/verbs';
import type { capabilityIndex } from './capabilities';
import { describeOperation } from './effects';
import { type RustEvidence, rustEvidence } from './rust-evidence';

type Index = ReturnType<typeof capabilityIndex>;
type Operation = Index['operations'][number];
type Spec = Index['routes'][number];

// These common library calls are weak evidence. Keep their names visible
// even on proposals. Resolved SDK calls are traversed separately.
const COMMON_CALLS = new Set([
  'Number',
  'String',
  'entries',
  'every',
  'exhaustive',
  'filter',
  'find',
  'flatMap',
  'fromEntries',
  'get',
  'has',
  'hasOwn',
  'includes',
  'isArray',
  'isFinite',
  'isInteger',
  'join',
  'keys',
  'map',
  'match',
  'otherwise',
  'push',
  'returnType',
  'slice',
  'some',
  'stringify',
  'toISOString',
  'toLowerCase',
  'trim',
  'with',
]);

const READS = new Set<SdkVerb>([
  'read',
  'listed',
  'searched',
  'queried',
  'checked',
]);
const SENDS = new Set<SdkVerb>(['sent', 'invited', 'scheduled']);
const REMOVALS = new Set<SdkVerb>([
  'removed',
  'unblocked',
  'unlinked',
  'unshared',
  'cancelled',
]);

// Activity is a display verb, not an authorization label. In particular,
// some POSTs query data and some DELETEs only remove a favorite.
function consistent(hint: Operation['hint'], key: string, activity: SdkVerb) {
  const method = key.split(' ')[1];
  if (hint === 'read')
    return READS.has(activity) && (method === 'GET' || method === 'POST');
  if (hint === 'send')
    return SENDS.has(activity) && (method === 'POST' || method === 'PUT');
  if (method === 'DELETE')
    return (
      REMOVALS.has(activity) || (hint === 'delete' && activity === 'deleted')
    );
  return (
    hint === 'write' &&
    (method === 'PATCH' || method === 'PUT' || method === 'POST') &&
    !READS.has(activity) &&
    !SENDS.has(activity) &&
    activity !== 'deleted'
  );
}

function trace(
  index: Index,
  operation: Operation,
  specs: Map<string, Spec>,
  handlers: Map<string, RustEvidence>
) {
  const visited = new Set([operation.definition]);
  const boundaries = new Set<string>();
  const routes = [];
  for (const id of visited) {
    const node = index.definitions[id];
    if (!node) throw new Error(`Missing definition ${id}`);
    for (const next of node.calls) visited.add(next);
    for (const boundary of node.boundaries) boundaries.add(boundary.expression);
    for (const { key, client, activity, callLine, branches } of node.requests) {
      const spec = specs.get(key);
      routes.push({
        key,
        client,
        activity: activity ?? null,
        file: node.file,
        line: callLine ?? node.line,
        branches: branches ?? [],
        operationId: spec?.operationId ?? null,
        deprecated: spec?.deprecated ?? null,
        rust: spec ? (handlers.get(key) ?? null) : null,
      });
    }
  }
  return { routes, boundaries: [...boundaries].sort() };
}

type Evidence = ReturnType<typeof trace>;

function reviewReasons(
  operation: Pick<Operation, 'hint' | 'annotations'>,
  { routes, boundaries }: Evidence
) {
  const reasons = [];
  if (!routes.length) reasons.push('no-route');
  if (routes.some((route) => route.rust?.responseShape))
    reasons.push('response-shape');
  if (routes.length > 1) reasons.push('multiple-routes');
  if (routes.some((route) => route.branches.length))
    reasons.push('conditional-route');
  if (routes.some((route) => !route.operationId)) reasons.push('missing-spec');
  if (routes.some((route) => route.deprecated))
    reasons.push('deprecated-route');
  if (routes.some((route) => !route.activity)) reasons.push('missing-activity');
  if (boundaries.some((name) => !COMMON_CALLS.has(name)))
    reasons.push('unresolved-call');
  if (operation.hint === 'read' && operation.annotations.openWorldHint)
    reasons.push('open-world-read');
  const [route] = routes;
  if (
    routes.length === 1 &&
    route?.activity &&
    !consistent(operation.hint, route.key, route.activity)
  ) {
    reasons.push('conflicting-signals');
  }
  return reasons;
}

export function classifyProposal(
  review: ReturnType<typeof describeOperation>,
  operation: Pick<Operation, 'hint' | 'annotations'>,
  evidence: Evidence
) {
  // Server-only edits are outside the SDK fingerprint. A newly detected
  // response discrepancy needs another review even when that hash matches.
  if (
    review.status === 'mapped' &&
    !evidence.routes.some((route) => route.rust?.responseShape)
  ) {
    return {
      status: 'mapped',
      effects: review.effects.map((effect) => effect.kind),
      reasons: [],
      fingerprint: review.fingerprint,
    } as const;
  }
  const reasons = reviewReasons(operation, evidence);
  if (review.status === 'stale') reasons.push('stale-review');
  const [route] = evidence.routes;
  if (reasons.length || !route?.activity) {
    const status = review.status === 'stale' ? 'stale' : 'review';
    return {
      status,
      effects: [],
      reasons,
      fingerprint: review.fingerprint,
    } as const;
  }

  const [service] = route.key.split(' ');
  return {
    status: 'proposed',
    effects: [`${service}.${route.activity}`],
    reasons,
    fingerprint: review.fingerprint,
  } as const;
}

// A shared route helps locate analogous reviews. Receivers and arguments
// can differ, so never transfer a decision or mark the analogue as mapped.
function routeSignature(hint: Operation['hint'], routes: Evidence['routes']) {
  return JSON.stringify([hint, routes.map(({ key, client }) => [key, client])]);
}

export function proposals(sdkRoot: string, index: Index, selected?: string) {
  if (
    selected !== undefined &&
    !index.operations.some((op) => op.name === selected)
  )
    throw new Error(`Unknown SDK operation ${selected}`);

  const specs = new Map(index.routes.map((route) => [route.key, route]));
  const handlers = rustEvidence(sdkRoot, index.routes);
  const reviewed = new Map<string, string[]>();
  const rows = index.operations.map((operation) => {
    const { name, hint, group } = operation;
    const root = index.definitions[operation.definition];
    if (!root) throw new Error(`Missing definition ${operation.definition}`);
    const evidence = trace(index, operation, specs, handlers);
    const result = classifyProposal(
      describeOperation(index, operation),
      operation,
      evidence
    );
    if (result.status === 'mapped' && evidence.routes.length) {
      const key = routeSignature(hint, evidence.routes);
      const matches = reviewed.get(key) ?? [];
      matches.push(name);
      reviewed.set(key, matches);
    }
    return {
      name,
      hint,
      group,
      file: root.file,
      line: root.line,
      ...result,
      ...evidence,
    };
  });

  const operations = rows
    .filter((row) => selected === undefined || row.name === selected)
    .map((row) => {
      const key = routeSignature(row.hint, row.routes);
      const reuse =
        row.status === 'mapped' ? [] : [...(reviewed.get(key) ?? [])].sort();
      return { ...row, reuse };
    });

  const groups = new Map<
    string,
    { fingerprint: string; effect: string; names: string[] }
  >();
  for (const row of operations) {
    if (row.status !== 'proposed') continue;
    const {
      fingerprint,
      effects: [effect],
    } = row;
    const group = groups.get(fingerprint) ?? { fingerprint, effect, names: [] };
    group.names.push(row.name);
    groups.set(fingerprint, group);
  }
  return {
    version: 1,
    summary: {
      total: operations.length,
      mapped: operations.filter((op) => op.status === 'mapped').length,
      stale: operations.filter((op) => op.status === 'stale').length,
      proposed: operations.filter((op) => op.status === 'proposed').length,
      review: operations.filter((op) => op.status === 'review').length,
      withRust: operations.filter((op) => op.routes.some((route) => route.rust))
        .length,
    },
    operations,
    groups: [...groups.values()].sort(
      (a, b) => b.names.length - a.names.length
    ),
  };
}
