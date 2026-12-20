/**
 * The effective set the web extension host follows (contract 6.2): team
 * profile installs plus the selected personal profile's installs; when both
 * hold a package, the team install runs.
 *
 * Calls `GET /extensions/effective` first (contract 6.5). When the running
 * server does not yet expose `/effective` (404 / 405 / `not_found`), falls
 * back cleanly to joining routes 3, 14 and 12 (`profiles`, `diagnostics`,
 * `permissions`). Non-404 errors (auth, network, 5xx) propagate directly.
 */
import type {
  Capability,
  EffectiveSet,
  EnabledPackage,
} from '@app/lib/extension-host/core/types';
import { fireAndForget } from '@core/util/fireAndForget';
import { useUserInfoQuery } from '@queries/auth/user-info';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import { onCleanup } from 'solid-js';
import {
  type ExtensionApiError,
  type ExtensionsClient,
  extensionsClient,
} from './client';
import { extensionKeys } from './keys';
import {
  invalidateExtensionState,
  subscribeExtensionsEffectiveBroadcast,
  unwrap,
} from './queries';
import type {
  EffectiveSetDto,
  InstallHealthDto,
  PermissionDto,
  ProfileDto,
  SafeModeDto,
} from './types';

/** Install rows that route: installed, enabled, with an active release. */
function routed(row: InstallHealthDto): row is InstallHealthDto & {
  activeVersion: string;
} {
  return row.state === 'installed' && row.enabled && row.activeVersion !== null;
}

/** The personal profile the caller's sessions use. */
export function selectedPersonalProfile(
  profiles: readonly ProfileDto[]
): ProfileDto | undefined {
  const personal = profiles.filter((p) => p.kind === 'personal');
  return personal.find((p) => p.selected) ?? personal.find((p) => p.isDefault);
}

/** A package an enable turned on for a time. */
export type TemporaryEnable = { expiresAt: Date; byAgent: boolean };

/** Temporary enables of each set the service returned, by package id. */
const temporaries = new WeakMap<EffectiveSet, Map<string, TemporaryEnable>>();

/** Safe mode record of each set the service returned. */
const safeModes = new WeakMap<EffectiveSet, SafeModeDto>();

/** The temporary enables of `set`, by package id; empty for a joined set. */
export function temporaryEnablesOf(
  set: EffectiveSet | undefined
): ReadonlyMap<string, TemporaryEnable> {
  return (set && temporaries.get(set)) ?? new Map();
}

/**
 * Milliseconds until the first temporary enable of `set` runs out, so the set
 * is read again right after; `false` when none runs out.
 */
export function refetchAtExpiry(
  set: EffectiveSet | undefined,
  now: number
): number | false {
  let first: number | undefined;
  for (const { expiresAt } of temporaryEnablesOf(set).values()) {
    const at = expiresAt.getTime();
    if (first === undefined || at < first) first = at;
  }
  return first === undefined ? false : Math.max(first - now, 0) + 1000;
}

/** Maps a `GET /extensions/effective` payload into the host's `EffectiveSet`. */
export function mapEffectiveSetDto(
  userId: string,
  dto: EffectiveSetDto
): EffectiveSet {
  const packages: EnabledPackage[] = dto.packages
    .map((pkg) => ({
      id: pkg.id,
      version: pkg.version,
      installId: pkg.installId,
      grantedCapabilities: pkg.grantedCapabilities as Capability[],
      ...(pkg.enabledParts != null
        ? { enabledParts: [...pkg.enabledParts].sort() }
        : {}),
    }))
    .sort((a, b) => a.id.localeCompare(b.id));
  const set: EffectiveSet = {
    identity: {
      userId: dto.identity.userId || userId,
      teamId: dto.identity.teamId ?? undefined,
      profileId: dto.identity.profileId,
    },
    packages,
    slotHolders: dto.slotHolders ?? {},
  };
  const temporary = new Map<string, TemporaryEnable>();
  for (const pkg of dto.packages) {
    if (!pkg.expiresAt) continue;
    temporary.set(pkg.id, {
      expiresAt: new Date(pkg.expiresAt),
      byAgent: pkg.enabledByAgent ?? false,
    });
  }
  if (temporary.size > 0) temporaries.set(set, temporary);
  if (dto.safeMode) safeModes.set(set, dto.safeMode);
  return set;
}

/** The caller's safe mode record carried by `set`, if any. */
export function safeModeOf(
  set: EffectiveSet | undefined
): SafeModeDto | undefined {
  return set && safeModes.get(set);
}

/** True when `/effective` is absent on the server so the client should fall back. */
function isMissingEffectiveRoute(error: ExtensionApiError): boolean {
  return (
    error.status === 404 ||
    error.status === 405 ||
    error.code === 'not_found' ||
    error.code === 'NOT_FOUND'
  );
}

/** Pure join, tested without a transport. Team installs come first and win. */
export function joinEffectiveSet(
  userId: string,
  profiles: readonly ProfileDto[],
  reads: readonly {
    profile: ProfileDto;
    health: readonly InstallHealthDto[];
    grants: readonly PermissionDto[];
  }[]
): EffectiveSet | undefined {
  const personal = selectedPersonalProfile(profiles);
  if (!personal) return undefined;
  const ordered = [
    ...reads.filter((r) => r.profile.kind === 'team'),
    ...reads.filter((r) => r.profile.profileId === personal.profileId),
  ];
  const packages = new Map<string, EnabledPackage>();
  for (const { health, grants } of ordered) {
    for (const row of health) {
      if (!routed(row) || packages.has(row.packageId)) continue;
      packages.set(row.packageId, {
        id: row.packageId,
        version: row.activeVersion,
        installId: row.installId,
        // The service only stores vocabulary names (contract 4.2).
        grantedCapabilities: grants
          .filter((g) => g.installId === row.installId)
          .map((g) => g.capability as Capability),
      });
    }
  }
  const team = profiles.find((p) => p.kind === 'team');
  return {
    identity: {
      userId,
      teamId: team?.teamId ?? undefined,
      profileId: personal.profileId,
    },
    packages: [...packages.values()].sort((a, b) => a.id.localeCompare(b.id)),
  };
}

export async function fetchEffectiveSet(
  client: ExtensionsClient,
  userId: string,
  signal?: AbortSignal
): Promise<EffectiveSet> {
  const direct = await client.effective(signal);
  if (direct.isOk()) return mapEffectiveSetDto(userId, direct.value);
  if (!isMissingEffectiveRoute(direct.error)) throw direct.error;

  const profiles = await unwrap(client.profiles(signal));
  const personal = selectedPersonalProfile(profiles);
  const relevant = profiles.filter(
    (p) => p.kind === 'team' || p.profileId === personal?.profileId
  );
  const reads = await Promise.all(
    relevant.map(async (profile) => {
      const [health, grants] = await Promise.all([
        unwrap(client.diagnostics(profile.profileId, undefined, signal)),
        unwrap(client.permissions(profile.profileId, signal)),
      ]);
      return { profile, health, grants };
    })
  );
  return (
    joinEffectiveSet(userId, profiles, reads) ?? {
      identity: { userId, teamId: undefined, profileId: '' },
      packages: [],
    }
  );
}

export function effectiveSetQueryOptions(
  client: ExtensionsClient,
  userId: string
) {
  return queryOptions({
    queryKey: extensionKeys.effective(userId).queryKey,
    queryFn: ({ signal }) => fetchEffectiveSet(client, userId, signal),
    // A failure keeps the last applied set in the host (FE-48).
    retry: 2,
    // A temporary enable runs out on the server; read the set again then and on focus.
    refetchInterval: (query: { state: { data?: EffectiveSet } }) =>
      refetchAtExpiry(query.state.data, Date.now()),
    refetchOnWindowFocus: true,
  });
}

/**
 * The effective set of the signed-in user, for `ExtensionHostProvider`.
 * Disabled until the user is known; never suspends the app. Writes through
 * the Extensions surface invalidate it (`invalidateExtensionState`).
 */
export function useExtensionEffectiveSetQuery(
  client: ExtensionsClient = extensionsClient
) {
  const user = useUserInfoQuery();
  onCleanup(
    subscribeExtensionsEffectiveBroadcast(() => {
      fireAndForget(
        invalidateExtensionState({ broadcast: false }),
        'extensions'
      );
    })
  );
  return useQuery(() => {
    const userId = user.data?.id;
    return {
      ...effectiveSetQueryOptions(client, userId ?? ''),
      enabled: userId !== undefined,
    };
  });
}
