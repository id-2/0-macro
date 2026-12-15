import type { Operation } from '../src/catalog';
import { assessPolicy } from '../src/policy';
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

export function policyReport(operations: Operation[], args: string[]) {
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
