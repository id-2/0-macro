import { adapterDigest } from './adapter-tools';
import type { capabilityIndex } from './capabilities';
import { files, generateAdapters } from './openapi';
import { proposals } from './proposals';

/** A route can be behind many SDK methods and a method can call many routes.
 * Preserve both directions without inheriting any SDK authorization. */
export function integrations(
  sdkRoot: string,
  index: ReturnType<typeof capabilityIndex>
) {
  const { operations } = proposals(sdkRoot, index);
  const { adapters, rejected, summary } = generateAdapters(files([]));
  const byRoute = new Map<string, Set<string>>();
  for (const operation of operations) {
    for (const route of operation.routes) {
      const names = byRoute.get(route.key) ?? new Set<string>();
      names.add(operation.name);
      byRoute.set(route.key, names);
    }
  }
  function methods(route: { service: string; method: string; path: string }) {
    return [
      ...(byRoute.get([route.service, route.method, route.path].join(' ')) ??
        []),
    ].sort();
  }
  return {
    version: 1,
    summary,
    adapters: adapters.map((adapter) => ({
      adapter,
      digest: adapterDigest(adapter),
      sdk: methods(adapter),
    })),
    rejected: rejected.map((route) => ({ ...route, sdk: methods(route) })),
    operations,
  };
}
