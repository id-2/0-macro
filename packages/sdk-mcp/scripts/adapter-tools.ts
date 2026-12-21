import { createHash } from 'node:crypto';
import { type Adapter, planRequest } from './openapi';

// A tool name survives changes in input shape. A review must not.
export function adapterDigest(adapter: Adapter) {
  return createHash('sha256').update(JSON.stringify(adapter)).digest('hex');
}

/** Local request planning only. Pin complete descriptors in trusted host
 * configuration. The caller must still authorize and send each plan. */
export function adapterTools(
  adapters: readonly Adapter[],
  pins: ReadonlySet<string>
) {
  const selected = new Map<string, Adapter>();
  for (const adapter of adapters) {
    if (!pins.has(adapterDigest(adapter))) continue;
    if (selected.has(adapter.name)) throw new Error('Duplicate adapter');
    selected.set(adapter.name, structuredClone(adapter));
  }
  return {
    list() {
      return [...selected.values()]
        .filter((adapter) => pins.has(adapterDigest(adapter)))
        .map(({ name, inputSchema }) => ({
          name,
          inputSchema: structuredClone(inputSchema),
        }));
    },
    plan(name: string, input: unknown) {
      const adapter = selected.get(name);
      if (!adapter || !pins.has(adapterDigest(adapter)))
        throw new Error('Adapter unavailable');
      return planRequest(adapter, input);
    },
  };
}
