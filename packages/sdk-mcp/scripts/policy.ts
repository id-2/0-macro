import type { Operation } from '../src/catalog';
import { assessPolicy, type PolicyAssessment } from '../src/policy';
import type { capabilityIndex } from './capabilities';
import { describeOperation, type EffectGraph } from './effects';

// Bind a review only after checking the SDK graph in this generation.
// The Worker receives small action labels, never compiler or source data.
export function attachEffects(
  operations: Operation[],
  index: EffectGraph & Pick<ReturnType<typeof capabilityIndex>, 'operations'>
) {
  const byName = new Map(index.operations.map((entry) => [entry.name, entry]));
  for (const operation of operations) {
    const entry = byName.get(operation.name);
    if (!entry) throw new Error(`Missing SDK operation ${operation.name}`);
    const review = describeOperation(index, entry);
    if (review.status !== 'unmapped') operation.shadowEffects = review.effects;
    if (review.status === 'mapped')
      operation.reviewFingerprint = review.fingerprint;
  }
}

// Counts only. An operator sees why the shadow policy would deny before
// switching to enforce, without operation names or call inputs.
export function policySummary(operations: Operation[]) {
  const status = { mapped: 0, unmapped: 0, stale: 0 };
  const decisions = { allow: 0, confirm: 0, deny: 0 };
  const reasons: Partial<Record<PolicyAssessment['reason'], number>> = {};
  for (const op of operations) {
    if (op.shadowEffects === undefined) status.unmapped++;
    else if (op.shadowEffects === null) status.stale++;
    else status.mapped++;
    const { decision, reason } = assessPolicy(op);
    decisions[decision]++;
    reasons[reason] = (reasons[reason] ?? 0) + 1;
  }
  return {
    version: 1,
    mode: 'shadow',
    summary: {
      operations: operations.length,
      status,
      decisions,
      reasons: Object.fromEntries(
        Object.entries(reasons).sort(([a], [b]) => a.localeCompare(b))
      ),
    },
  };
}

export function policyReport(operations: Operation[], args: string[]) {
  if (args[0] === '--summary') {
    if (args.length > 1) throw new Error('Expected --summary alone');
    return policySummary(operations);
  }
  const [name, json] = args;
  if (args.length > 2) throw new Error('Expected [operation [options-json]]');
  const selected =
    name === undefined
      ? operations
      : operations.filter((op) => op.name === name);
  if (!selected.length) throw new Error(`Unknown SDK operation ${name}`);
  const options: unknown = json === undefined ? undefined : JSON.parse(json);
  return {
    version: 1,
    mode: 'shadow',
    operations: selected.map((op) => ({
      name: op.name,
      ...assessPolicy(op, options),
    })),
  };
}
