import { z } from 'zod';
import type { Operation } from '../src/catalog';
import { assessPolicy } from '../src/policy';
import type { capabilityIndex } from './capabilities';
import { reportHost } from './effect-report';

type HostRow = ReturnType<typeof reportHost>[number];
const request = z.strictObject({
  sdk: z
    .array(
      z.strictObject({
        name: z.string().min(1),
        options: z.unknown().optional(),
      })
    )
    .default([]),
  host: z.array(z.string().min(1)).default([]),
});

function unique(names: string[]) {
  if (new Set(names).size !== names.length) throw new Error('Duplicate method');
  return names.sort();
}

// These two documented differences match the additional checks in the
// opt-in package broker. Refuse any new or changed disagreement.
function rights(row: HostRow) {
  const { broker, testing, documented, name } = row;
  if (!broker || broker !== testing)
    throw new Error('Check broker tables for ' + name);
  const declared = documented.join(' ');
  if (declared === broker) return [broker];
  if (
    name === 'sessions.fork' &&
    broker === 'sessions.start' &&
    declared === 'sessions.read sessions.start'
  )
    return documented;
  if (
    name === 'sessions.setTask' &&
    broker === 'tasks.write' &&
    declared === 'sessions.link'
  )
    return [...documented, broker];
  throw new Error('Check extension requirements for ' + name);
}

function hostPlan(host: HostRow[], methods: string[]) {
  const selected = unique(methods);
  if (!selected.length)
    return { methods: [], capabilities: [], additionalMethods: [] };
  const requirements = new Map(host.map((row) => [row.name, rights(row)]));
  const capabilities = new Set<string>();
  for (const method of selected) {
    const required = requirements.get(method);
    if (!required) throw new Error('Unknown extension method ' + method);
    for (const right of required) capabilities.add(right);
  }
  const additionalMethods = [...requirements]
    .filter(
      ([method, required]) =>
        !selected.includes(method) &&
        required.every((right) => capabilities.has(right))
    )
    .map(([method]) => method)
    .sort();
  return {
    methods: selected,
    capabilities: [...capabilities].sort(),
    additionalMethods,
  };
}

/** Derive a review candidate, with neither a bearer nor a mechanism to install it. */
export function profileCandidate(
  operations: readonly Operation[],
  host: HostRow[],
  input: unknown
) {
  const { sdk, host: methods } = request.parse(input);
  if (!sdk.length && !methods.length)
    throw new Error('Expected at least one method');
  const selected = unique(sdk.map((item) => item.name));
  const byName = new Map(operations.map((op) => [op.name, op]));
  const effects = new Set<string>();
  const evidence = sdk
    .map(({ name, options }) => {
      const op = byName.get(name);
      if (!op?.reviewFingerprint)
        throw new Error('No current review for ' + name);
      const assessment = assessPolicy(op, options);
      if (assessment.decision === 'deny')
        throw new Error('Unusable method ' + name);
      if (assessment.reason === 'conditional')
        throw new Error('Specify one supported branch for ' + name);
      if (
        assessment.decision === 'confirm' &&
        !(
          name === 'Document.delete' &&
          assessment.effects.length === 1 &&
          assessment.effects[0] === 'document.purge'
        )
      )
        throw new Error('No confirmation handler for ' + name);
      for (const effect of assessment.effects) effects.add(effect);
      return { name, fingerprint: op.reviewFingerprint, ...assessment };
    })
    .sort((a, b) => a.name.localeCompare(b.name));
  // Worker profiles use a single effects list for all named operations.
  // Unioning two requests must never silently enable a different branch.
  for (const row of evidence) {
    const all = byName.get(row.name)?.shadowEffects ?? [];
    if (
      all.some(({ kind }) => effects.has(kind) && !row.effects.includes(kind))
    )
      throw new Error('Split conflicting branches into separate profiles');
  }
  return {
    version: 1,
    worker: { operations: selected, effects: [...effects].sort() },
    requiresApproval: evidence.some((row) => row.decision === 'confirm'),
    evidence,
    extension: hostPlan(host, methods),
  };
}

export function profileReport(
  sdkRoot: string,
  index: ReturnType<typeof capabilityIndex>,
  operations: Operation[]
) {
  const input = process.argv[3];
  if (process.argv.length !== 4 || !input)
    throw new Error('Expected one profile request in JSON');
  return profileCandidate(
    operations,
    reportHost(sdkRoot, index),
    JSON.parse(input)
  );
}
