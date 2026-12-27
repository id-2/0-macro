import { fireAndForget } from '@core/util/fireAndForget';
import { queryClient } from '@queries/client';
import { queryOptions } from '@tanstack/solid-query';
import type { Result } from 'neverthrow';
import type { ExtensionApiError, ExtensionsClient } from './client';
import { extensionKeys } from './keys';
import type {
  CatalogPageDto,
  CatalogQuery,
  InstallHealthDto,
  PackageDetailDto,
  PermissionDto,
} from './types';

/** Thrown by query functions so TanStack keeps the code for the view. */
export class ExtensionQueryError extends Error {
  constructor(readonly failure: ExtensionApiError) {
    super(`extensions: ${failure.code}`);
  }
}

export async function unwrap<T>(
  result: Promise<Result<T, ExtensionApiError>>
): Promise<T> {
  const settled = await result;
  if (settled.isErr()) throw new ExtensionQueryError(settled.error);
  return settled.value;
}

const RETRY_UNREACHABLE = (count: number, error: unknown) =>
  count < 2 &&
  error instanceof ExtensionQueryError &&
  error.failure.code === 'unreachable';

/** A catalog page with the install health of the profile it was read for. */
export type CatalogView = { page: CatalogPageDto; health: InstallHealthDto[] };

/** A package card: detail, its install health and the profile's live grants of it. */
export type PackageView = {
  detail: PackageDetailDto;
  health: InstallHealthDto | undefined;
  grants: PermissionDto[];
};

// Module-scope factories (FE-69): the cached callbacks close over plain
// inputs, never over component accessors.

export function profilesQueryOptions(client: ExtensionsClient) {
  return queryOptions({
    queryKey: extensionKeys.profiles.queryKey,
    queryFn: ({ signal }) => unwrap(client.profiles(signal)),
    retry: RETRY_UNREACHABLE,
  });
}

/** Routes 1 and 14 in parallel: the service joins install state only on the card route. */
export function catalogQueryOptions(
  client: ExtensionsClient,
  profileId: string,
  request: CatalogQuery
) {
  return queryOptions({
    queryKey: extensionKeys.catalog(profileId, request).queryKey,
    queryFn: async ({ signal }): Promise<CatalogView> => {
      const [page, health] = await Promise.all([
        unwrap(client.catalog({ ...request, profileId }, signal)),
        unwrap(client.diagnostics(profileId, undefined, signal)),
      ]);
      return { page, health };
    },
    retry: RETRY_UNREACHABLE,
  });
}

/** Routes 2, 14 and 12 in parallel. */
export function detailsQueryOptions(
  client: ExtensionsClient,
  profileId: string,
  packageId: string
) {
  return queryOptions({
    queryKey: extensionKeys.details(profileId, packageId).queryKey,
    queryFn: async ({ signal }): Promise<PackageView> => {
      const [detail, health, permissions] = await Promise.all([
        unwrap(client.packageDetail(packageId, profileId, signal)),
        unwrap(client.diagnostics(profileId, packageId, signal)),
        unwrap(client.permissions(profileId, signal)),
      ]);
      return {
        detail,
        health: health.find((h) => h.packageId === packageId),
        grants: permissions.filter((p) => p.packageId === packageId),
      };
    },
    retry: RETRY_UNREACHABLE,
  });
}

/** BroadcastChannel name shared across same-origin tabs for live extension updates. */
export const EXTENSIONS_EFFECTIVE_CHANNEL = 'rox:extensions-effective';

export type InvalidateExtensionStateOptions = {
  broadcast?: boolean;
};

export function broadcastExtensionsEffectiveChanged(): void {
  if (typeof BroadcastChannel === 'undefined') return;
  let channel: BroadcastChannel | undefined;
  try {
    channel = new BroadcastChannel(EXTENSIONS_EFFECTIVE_CHANNEL);
    channel.postMessage({ type: 'invalidate' });
  } catch {
    // Restricted or embedded browser contexts may disallow BroadcastChannel.
  } finally {
    try {
      channel?.close();
    } catch {
      // Ignore close errors during cleanup.
    }
  }
}

/**
 * Subscribes to cross-tab extension effective-set invalidations on
 * `BroadcastChannel('rox:extensions-effective')`. Returns a dispose callback
 * that detaches the listener and closes the channel.
 */
export function subscribeExtensionsEffectiveBroadcast(
  onInvalidate: () => void
): () => void {
  if (typeof BroadcastChannel === 'undefined') return () => {};
  let channel: BroadcastChannel;
  try {
    channel = new BroadcastChannel(EXTENSIONS_EFFECTIVE_CHANNEL);
  } catch {
    return () => {};
  }
  const handleMessage = () => {
    onInvalidate();
  };
  channel.addEventListener('message', handleMessage);
  return () => {
    try {
      channel.removeEventListener('message', handleMessage);
      channel.close();
    } catch {
      // Ignore close errors during teardown.
    }
  };
}

/**
 * After a change to a profile: catalog pages and cards of every profile
 * re-read (a team profile change shows in personal views that inherit it),
 * the profile list's install counts, and the effective set the extension
 * host follows. Broadcasts across sibling tabs unless `broadcast` is false.
 */
export function invalidateExtensionState(
  options: InvalidateExtensionStateOptions = {}
) {
  if (options.broadcast !== false) {
    broadcastExtensionsEffectiveChanged();
  }
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: extensionKeys.catalog._def }),
    queryClient.invalidateQueries({ queryKey: extensionKeys.details._def }),
    queryClient.invalidateQueries({
      queryKey: extensionKeys.profiles.queryKey,
    }),
    queryClient.invalidateQueries({ queryKey: extensionKeys.effective._def }),
  ]);
}

/**
 * Reads the signed test bundle, trying again when the service cannot be
 * reached: nothing else reads it until the package is enabled again. Each read
 * asks the service, which decides whether the person still has it enabled, so
 * aborting drops the request instead of leaving it for the next read to join.
 */
export function readTestBundle(
  client: Pick<ExtensionsClient, 'testBundle'>,
  packageId: string,
  version: string,
  signal: AbortSignal
) {
  const { queryKey } = extensionKeys.testBundle(packageId, version);
  signal.addEventListener(
    'abort',
    () =>
      fireAndForget(
        queryClient.cancelQueries({ queryKey, exact: true }),
        'extension-host'
      ),
    { once: true }
  );
  return queryClient.fetchQuery({
    queryKey,
    queryFn: ({ signal }) =>
      unwrap(client.testBundle(packageId, version, signal)),
    retry: RETRY_UNREACHABLE,
    staleTime: 0,
    gcTime: 0,
  });
}
