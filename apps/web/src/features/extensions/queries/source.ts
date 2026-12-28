/**
 * Adapter from the management API (P9, `/extensions` on
 * document_storage_service) to the surface's vocabulary in `core/types.ts`.
 *
 * The API returns message keys and ids; display text, platforms, source,
 * license and listing keys come from the release's manifest, which the web
 * bundle carries as data (`EXTENSION_MANIFESTS`). Fields the API does not
 * carry get a stated default here; each one is listed in the R1 README.
 */

import type { HostManifest } from '@app/lib/extension-host/core/types';
import { EXTENSION_MANIFESTS } from '@app/lib/extension-host/manifests.generated';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import type {
  ExtensionApiError,
  ExtensionsClient,
} from '@queries/extensions/client';
import { selectedPersonalProfile } from '@queries/extensions/effective-set';
import {
  type CatalogView,
  catalogQueryOptions,
  detailsQueryOptions,
  ExtensionQueryError,
  invalidateExtensionState,
  type PackageView,
  profilesQueryOptions,
} from '@queries/extensions/queries';
import type {
  ApplyOutcomeDto,
  CatalogItemDto,
  InstallHealthDto,
  PermissionDeltaDto,
  PermissionRequirementDto,
  PlanDto,
  ProfileDto,
} from '@queries/extensions/types';
import type { ExtensionBotPreview } from '@service-storage/generated/schemas/extensionBotPreview';
import { useQuery } from '@tanstack/solid-query';
import { err, ok, type Result } from 'neverthrow';
import type { Accessor } from 'solid-js';
import type {
  CatalogInput,
  ExtensionResult,
  ExtensionsSource,
  Loadable,
} from '../context/extensions-context';
import {
  type AccessLevel,
  type ApplyOutcome,
  CHANGE_KINDS,
  type ChangeKind,
  type ContributionToggle,
  type ExtensionDetails,
  type ExtensionFailure,
  type ExtensionListing,
  type ExtensionPlatform,
  type ExtensionSummary,
  type InstallState,
  type LocalizedText,
  type PermissionSpec,
  type Plan,
  type PlatformSupport,
  type ProfileList,
  type SlotHolderEntry,
} from '../core/types';
import { invalidateBots } from './bot-cache';
import {
  applyExtensionThemeTokens,
  clearExtensionThemeTokens,
  fetchActiveTheme,
  fetchContributionToggles,
  fetchPacks,
  fetchSlotHolders,
  saveActiveTheme,
  saveContributionToggle,
  saveSlotHolder,
} from './governance';

/** Codes after which the same request may succeed. */
const RETRYABLE = new Set([
  'unreachable',
  'SERVER_ERROR',
  'operation_in_progress',
  'host_unavailable',
  'catalog_stale',
]);

export function toFailure(error: ExtensionApiError): ExtensionFailure {
  return { code: error.code, retryable: RETRYABLE.has(error.code) };
}

export function failureOf(error: unknown): ExtensionFailure | undefined {
  if (!error) return undefined;
  if (error instanceof ExtensionQueryError) return toFailure(error.failure);
  return { code: 'unknown', retryable: true };
}

/** Package message lookup: `(packageId, key)` to text in the interface language. */
export type PackageText = (packageId: string, key: string) => string;

/** Manifests of the releases this build carries, newest first per package. */
export type ManifestLookup = (
  packageId: string,
  version?: string
) => HostManifest | undefined;

export function bundledManifest(
  manifests: readonly HostManifest[]
): ManifestLookup {
  return (packageId, version) =>
    manifests.find(
      (m) => m.id === packageId && (!version || m.version === version)
    ) ?? manifests.find((m) => m.id === packageId);
}

const appManifest = bundledManifest(EXTENSION_MANIFESTS);

/** Package messages are registered under `<namespace>.<key>` (contract 4.1). */
function manifestText(manifest: HostManifest | undefined, key: string): string {
  if (!manifest) return key;
  return t(`${manifest.locales.namespace}.${key}` as Parameters<typeof t>[0]);
}

const appPackageText: PackageText = (packageId, key) =>
  manifestText(appManifest(packageId), key);

/** The package's display name, else its id. */
function packageName(deps: SourceDeps, packageId: string): string {
  const nameKey = deps.manifest(packageId)?.display.nameKey;
  return nameKey ? deps.text(packageId, nameKey) : packageId;
}

function packageNames(
  deps: SourceDeps,
  packageIds: readonly string[]
): Record<string, string> {
  return Object.fromEntries(
    packageIds.map((id) => [id, packageName(deps, id)])
  );
}

type ManifestPermission = HostManifest['permissions'][number];

/** What the declared scope names: hosts, a tool, object types. */
function scopeNamesOf(declared: ManifestPermission | undefined): string[] {
  const scope = declared?.scope;
  if (!scope) return [];
  if (scope.kind === 'hosts') return [...scope.patterns];
  if (scope.kind === 'machineTool') return [scope.tool];
  if (scope.kind === 'secretOperation') return [...(scope.allowedHosts ?? [])];
  return [];
}

export type SourceDeps = { text: PackageText; manifest: ManifestLookup };

export const APP_DEPS: SourceDeps = {
  text: appPackageText,
  manifest: appManifest,
};

/** `deps` that read a package this build lacks from the manifest its row carries. */
function depsOf(deps: SourceDeps, item: CatalogItemDto): SourceDeps {
  const { manifest, packageId } = item;
  if (!manifest) return deps;
  return {
    text: (id, key) =>
      id === packageId ? manifestText(manifest, key) : deps.text(id, key),
    manifest: (id, version) =>
      id === packageId ? manifest : deps.manifest(id, version),
  };
}

/** Text already in the interface language; `pickText` falls back to `en`. */
function localized(text: string): LocalizedText {
  return { en: text };
}

/** The manifest's `desktop` covers the three desktop systems the surface names. */
function platformsOf(manifest: HostManifest | undefined): PlatformSupport[] {
  const supported = new Set(manifest?.platforms ?? []);
  const row = (platform: ExtensionPlatform, on: boolean): PlatformSupport => ({
    platform,
    support: on ? 'full' : 'none',
  });
  return [
    row('web', supported.has('web')),
    row('macos', supported.has('desktop')),
    row('windows', supported.has('desktop')),
    row('linux', supported.has('desktop')),
    row('ios', supported.has('ios')),
    row('android', supported.has('android')),
  ];
}

/** Highest access a capability set asks for (contract 4.2 nouns). */
export function accessOf(capabilities: readonly string[]): AccessLevel {
  if (capabilities.includes('computer.control')) return 'computer';
  if (capabilities.includes('process.launch')) return 'process';
  if (
    capabilities.some(
      (c) => c.startsWith('network.') || c === 'connections.use'
    )
  )
    return 'external';
  if (capabilities.some((c) => !c.endsWith('.read'))) return 'write';
  return 'read';
}

function permissionSpec(
  deps: SourceDeps,
  packageId: string,
  capability: string,
  scope: string,
  declared: ManifestPermission | undefined,
  reasonKey: string | undefined,
  required: boolean
): PermissionSpec {
  const scopeNames = scopeNamesOf(declared);
  return {
    capability,
    // The API and the manifest have no display name; `permission-text.ts` has.
    title: localized(capability),
    access: capability.endsWith('.read') ? 'read' : 'write',
    scope,
    scopeNames: scopeNames.length > 0 ? scopeNames : undefined,
    required,
    reason: localized(reasonKey ? deps.text(packageId, reasonKey) : ''),
  };
}

function manifestPermissions(
  deps: SourceDeps,
  manifest: HostManifest | undefined
): PermissionSpec[] {
  if (!manifest) return [];
  return manifest.permissions.map((p) =>
    permissionSpec(
      deps,
      manifest.id,
      p.capability,
      p.scope?.kind ?? 'team',
      p,
      p.reasonKey,
      !p.optional
    )
  );
}

function requirementSpecs(
  deps: SourceDeps,
  packageId: string,
  requirements: readonly PermissionRequirementDto[],
  manifest: HostManifest | undefined
): PermissionSpec[] {
  return requirements.map((r) => {
    const declared =
      manifest?.permissions.find(
        (p) =>
          p.capability === r.capability && (p.scope?.kind ?? 'team') === r.scope
      ) ?? manifest?.permissions.find((p) => p.capability === r.capability);
    return permissionSpec(
      deps,
      packageId,
      r.capability,
      r.scope,
      declared,
      declared?.reasonKey ?? r.reasonKey,
      declared ? !declared.optional : true
    );
  });
}

export function toListing(
  sourceDeps: SourceDeps,
  item: CatalogItemDto,
  requirements?: readonly PermissionRequirementDto[]
): ExtensionListing {
  const deps = depsOf(sourceDeps, item);
  const manifest = deps.manifest(item.packageId, item.latestVersion);
  const text = (key: string | undefined) =>
    localized(key ? deps.text(item.packageId, key) : '');
  const permissions =
    requirements && requirements.length > 0
      ? requirementSpecs(deps, item.packageId, requirements, manifest)
      : manifestPermissions(deps, manifest);
  const upstream = manifest?.source.upstream;
  return {
    id: item.packageId,
    displayName: text(manifest?.display.nameKey ?? item.nameKey),
    task: text(
      manifest?.listing?.taskKey ??
        manifest?.display.summaryKey ??
        item.summaryKey
    ),
    example: text(manifest?.listing?.exampleKey),
    version: item.latestVersion,
    categories: item.categories,
    capabilities: (manifest?.listing?.capabilityKeys ?? []).map((k) => text(k)),
    platforms: platformsOf(manifest),
    publisher: {
      id: manifest?.publisher.id ?? item.publisher,
      name: manifest?.publisher.name ?? item.publisher,
      // Every listed release passed the signed index; an untrusted index
      // answers 503 `catalog_untrusted` instead of a page.
      verified: true,
    },
    source: {
      kind: manifest?.source.kind ?? 'original',
      upstreamName: upstream?.path,
      upstreamUrl: upstream?.repository,
    },
    license: manifest?.license ?? '',
    permissions,
    connections: [],
    dependencies: (manifest?.dependencies ?? []).map((d) => ({
      id: d.id,
      name: packageName(sourceDeps, d.id),
      range: `>=${d.version.min} <${d.version.below}`,
      optional: d.optional ?? false,
    })),
    access: accessOf(permissions.map((p) => p.capability)),
    // The service admits a release only when its SDK range holds this build's SDK.
    compat: {
      ok: item.compatibility.ok,
      range: manifest?.compatibility.rox,
    },
    firstRun: manifest?.listing?.firstRun
      ? { label: text(manifest.listing.firstRun.labelKey) }
      : undefined,
    revocation: undefined,
  };
}

/** Install state of one package in one profile; null when it has no live install. */
export function toInstallState(
  item: CatalogItemDto,
  health: InstallHealthDto | undefined,
  options: {
    bundledVersions?: readonly string[];
    requirements?: readonly PermissionRequirementDto[];
  } = {}
): InstallState | null {
  const live = health && health.state !== 'removed' ? health : undefined;
  if (!live && item.installedVersion === null) return null;
  const activeVersion = live?.activeVersion ?? item.installedVersion;
  const previousVersion = live?.previousVersion ?? null;
  return {
    installed: true,
    enabled: live?.enabled ?? false,
    activeVersion,
    previousVersion,
    canRollback:
      previousVersion !== null &&
      (options.bundledVersions?.includes(previousVersion) ?? true),
    restartPending:
      live && live.restartPending !== 'none'
        ? { reason: live.restartPending }
        : null,
    health: (() => {
      const extended = live as
        | (InstallHealthDto & {
            savedState?: string;
            activationState?: string;
            activationMs?: number | null;
            chunkBytes?: number | null;
            lastCrashReport?: {
              contributionId: string;
              errorMessage: string;
              occurredAt: string;
            } | null;
            dependencyEdges?: {
              toPackage: string;
              optional: boolean;
              satisfied: boolean;
            }[];
          })
        | undefined;
      return {
        status: live?.status ?? 'ok',
        savedState: extended?.savedState,
        activationState: extended?.activationState,
        activationMs: extended?.activationMs ?? undefined,
        chunkBytes: extended?.chunkBytes ?? undefined,
        lastCrashReport: extended?.lastCrashReport ?? undefined,
        dependencyEdges: extended?.dependencyEdges,
        code: live?.lastError?.code ?? live?.lastOperation?.code ?? undefined,
        checkedAt: live?.lastError?.at,
      };
    })(),
    update:
      activeVersion !== null && activeVersion !== item.latestVersion
        ? {
            version: item.latestVersion,
            compatible: item.compatibility.ok && !item.revoked,
            widens: false,
          }
        : null,
    // Team policy is the service's; a refused change answers `policy_denied`.
    policy: { allowed: true },
    grants: (options.requirements ?? []).map((r) => ({
      capability: r.capability,
      scope: r.scope,
      status: r.granted ? 'granted' : 'pending',
    })),
    missingConnections: [],
    lastOperation: live?.lastOperation
      ? {
          operationId: live.lastOperation.operationId,
          status: live.lastOperation.phase,
        }
      : undefined,
  };
}

function matchesFilters(
  summary: ExtensionSummary,
  input: CatalogInput
): boolean {
  const { listing, state } = summary;
  if (input.scope === 'installed' && !state?.installed) return false;
  if (input.scope === 'updates' && !state?.update) return false;
  if (input.compat === 'compatible' && !listing.compat.ok) return false;
  if (
    input.platform &&
    listing.platforms.find((p) => p.platform === input.platform)?.support ===
      'none'
  )
    return false;
  if (input.access && listing.access !== input.access) return false;
  return true;
}

/** A template becomes a bot, not a package of the profile, so it has its own tab. */
function isBotTemplate(item: CatalogItemDto & { bot?: unknown }): boolean {
  return item.bot != null;
}

export function toSummaries(
  deps: SourceDeps,
  view: CatalogView,
  input: CatalogInput
): ExtensionSummary[] {
  const health = new Map(view.health.map((h) => [h.packageId, h]));
  return view.page.items
    .filter((item) => !isBotTemplate(item))
    .map((item) => ({
      listing: toListing(deps, item),
      state: toInstallState(item, health.get(item.packageId)),
    }))
    .filter((summary) => matchesFilters(summary, input));
}

export function toDetails(
  deps: SourceDeps,
  view: PackageView
): ExtensionDetails {
  const { detail } = view;
  return {
    listing: toListing(deps, detail.item, detail.permissions),
    state: toInstallState(detail.item, view.health, {
      bundledVersions: detail.bundledVersions,
      requirements: detail.permissions,
    }),
    releases: detail.bundledVersions.map((version) => ({
      version,
      // The API has no release dates or content hashes yet.
      publishedAt: '',
      contentHash: '',
      revoked: false,
    })),
    verification: { status: 'verified' },
  };
}

export function toProfiles(dto: readonly ProfileDto[]): ProfileList {
  return {
    selectedId:
      selectedPersonalProfile(dto)?.profileId ?? dto[0]?.profileId ?? '',
    profiles: dto.map((p) => ({
      id: p.profileId,
      name: p.name,
      kind: p.kind,
      isDefault: p.isDefault,
      installedCount: p.installs,
    })),
  };
}

function isChangeKind(kind: string): kind is ChangeKind {
  return (CHANGE_KINDS as readonly string[]).includes(kind);
}

function deltaSpecs(
  deps: SourceDeps,
  deltas: readonly PermissionDeltaDto[]
): PermissionSpec[] {
  return deltas.map((d) => {
    const declared = deps
      .manifest(d.packageId)
      ?.permissions.find((p) => p.capability === d.capability);
    return permissionSpec(
      deps,
      d.packageId,
      d.capability,
      d.scope,
      declared,
      declared?.reasonKey,
      !declared?.optional
    );
  });
}

export function toPlan(deps: SourceDeps, dto: PlanDto): Plan {
  const effect: PlanDto['effect'] & { bot?: ExtensionBotPreview | null } =
    dto.effect;
  return {
    planId: dto.planId,
    profileId: dto.profileId,
    digest: dto.digest,
    changes: dto.changes.flatMap((c) =>
      isChangeKind(c.kind)
        ? [
            {
              kind: c.kind,
              packageId: c.packageId,
              version: c.version ?? undefined,
              ttl: c.ttl ?? undefined,
            },
          ]
        : []
    ),
    consent: dto.consent,
    expiresAt: dto.expiresAt,
    effect: {
      newDependencies: dto.effect.newDependencies.map((id) =>
        packageName(deps, id)
      ),
      permissionsAdded: deltaSpecs(deps, dto.effect.permissionsAdded),
      permissionsRemoved: deltaSpecs(deps, dto.effect.permissionsRemoved),
      widens: dto.effect.widens,
      agentsAffected: dto.effect.blastRadius.agentsAffected,
      restart: dto.effect.restart === 'none' ? 'none' : 'pending',
      dataKept: dto.effect.removalConsequences.includes('data_kept'),
      blockedBy: dto.effect.blockedBy.map(({ code }) => ({ code })),
      bot: effect.bot ?? undefined,
    },
  };
}

/**
 * A browser never consents on a program's behalf, so the service answers a
 * person's apply without `confirmation_required`; if it does, the plan
 * needs a new consent and reads as refused with `consent_missing`.
 */
export function toOutcome(
  dto: ApplyOutcomeDto & { botId?: string | null }
): ApplyOutcome {
  if (dto.application === 'confirmation_required')
    return { application: 'refused', code: 'consent_missing' };
  return {
    application: dto.application,
    code: dto.code ?? undefined,
    restored: dto.restored ?? undefined,
    activeVersion: dto.activeVersion ?? undefined,
    botId: dto.botId ?? undefined,
  };
}

/** Queries over the shared TanStack cache; created under the consuming owner. */
export function loadable<T, D>(
  query: {
    data: D | undefined;
    isPending: boolean;
    isFetching: boolean;
    error: unknown;
    refetch: () => Promise<unknown>;
  },
  enabled: Accessor<boolean>,
  map: (data: D) => T
): Loadable<T> {
  return {
    data: () => (query.data === undefined ? undefined : map(query.data)),
    loading: () => enabled() && query.isPending,
    failure: () => failureOf(query.error),
    retry: () => {
      fireAndForget(query.refetch(), 'extensions');
    },
  };
}

export async function settle<T, R>(
  result: Promise<Result<T, ExtensionApiError>>,
  map: (value: T) => R
): ExtensionResult<R> {
  const settled = await result;
  return settled.isErr()
    ? err(toFailure(settled.error))
    : ok(map(settled.value));
}

/** The apply route of a plan: its first change (the surface plans one change at a time). */
function applyTarget(plan: Plan) {
  const change = plan.changes[0];
  return change
    ? { route: change.kind, packageId: change.packageId }
    : undefined;
}

export function createExtensionsSource(
  client: ExtensionsClient,
  deps: SourceDeps = APP_DEPS
): ExtensionsSource {
  const named = (entry: SlotHolderEntry): SlotHolderEntry => ({
    ...entry,
    names: packageNames(deps, [
      ...entry.candidates,
      ...(entry.winner ? [entry.winner] : []),
    ]),
  });

  function titled(
    packageId: string,
    toggle: ContributionToggle
  ): ContributionToggle {
    const part = deps
      .manifest(packageId)
      ?.contributions.find((c) => c.id === toggle.contributionId);
    return part && 'titleKey' in part && part.titleKey
      ? { ...toggle, title: deps.text(packageId, part.titleKey) }
      : toggle;
  }

  async function apply(plan: Plan): ExtensionResult<ApplyOutcome> {
    const target = applyTarget(plan);
    if (!target) return err({ code: 'invalid_input', retryable: false });
    const result = await settle(
      client.apply(target.route, plan.profileId, target.packageId, {
        planId: plan.planId,
        digest: plan.digest,
      }),
      toOutcome
    );
    // Whatever happened, the profile may have changed: re-read it.
    await invalidateExtensionState({ broadcast: result.isOk() });
    if (result.isOk() && result.value.botId)
      fireAndForget(invalidateBots(), 'extensions');
    return result;
  }

  return {
    profiles() {
      const query = useQuery(() => profilesQueryOptions(client));
      return loadable(query, () => true, toProfiles);
    },
    catalog(input: Accessor<CatalogInput | undefined>) {
      const query = useQuery(() => {
        const current = input();
        if (!current)
          return { ...catalogQueryOptions(client, '', {}), enabled: false };
        return catalogQueryOptions(client, current.profileId, {
          query: current.query || undefined,
          category: current.category,
        });
      });
      return loadable(
        query,
        () => input() !== undefined,
        (view) => {
          const current = input();
          return current ? toSummaries(deps, view, current) : [];
        }
      );
    },
    details(input) {
      const query = useQuery(() => {
        const current = input();
        if (!current)
          return { ...detailsQueryOptions(client, '', ''), enabled: false };
        return detailsQueryOptions(
          client,
          current.profileId,
          current.packageId
        );
      });
      return loadable(
        query,
        () => input() !== undefined,
        (view) => toDetails(deps, view)
      );
    },
    plan: (profileId, changes) =>
      settle(
        client.plan(
          profileId,
          changes.map((c) => ({
            kind: c.kind,
            packageId: c.packageId,
            version: c.version,
            bot: c.bot,
          }))
        ),
        (dto) => toPlan(deps, dto)
      ),
    consent: (plan) =>
      settle(
        client.consent(plan.profileId, plan.planId, plan.digest),
        () => undefined
      ),
    apply,
    // Apply is idempotent on the plan id: repeating it returns the stored
    // outcome, or `unknown` while the operation still runs.
    operation: apply,
    async revoke(profileId, packageId, capabilities, operationId) {
      const result = await settle(
        client.revoke(profileId, packageId, { operationId, capabilities }),
        () => undefined
      );
      await invalidateExtensionState({ broadcast: result.isOk() });
      return result;
    },
    async checkHealth(profileId, packageId) {
      const result = await settle(
        client.diagnostics(profileId, packageId),
        () => undefined
      );
      await invalidateExtensionState({ broadcast: false });
      return result;
    },
    slotHolders: (profileId) =>
      settle(fetchSlotHolders(profileId), (value) => value.map(named)),
    async setSlotHolder(profileId, slotId, qualifier, choice) {
      const result = await settle(
        saveSlotHolder(profileId, slotId, qualifier, choice),
        named
      );
      await invalidateExtensionState({ broadcast: result.isOk() });
      return result;
    },
    packs: () =>
      settle(fetchPacks(), (value) =>
        value.map((pack) => ({
          ...pack,
          names: packageNames(deps, pack.packages),
        }))
      ),
    activeTheme: (profileId) =>
      settle(fetchActiveTheme(profileId), (value) => value),
    async setActiveTheme(profileId, input) {
      const result = await settle(
        saveActiveTheme(profileId, input),
        (value) => value
      );
      if (result.isOk()) {
        if (result.value) {
          applyExtensionThemeTokens(result.value.tokens);
        } else {
          clearExtensionThemeTokens(Object.keys(input.tokens));
        }
      }
      return result;
    },
    contributionToggles: (profileId, packageId) =>
      settle(fetchContributionToggles(profileId, packageId), (value) =>
        value.map((toggle) => titled(packageId, toggle))
      ),
    async setContributionToggle(
      profileId,
      packageId,
      contributionId,
      disabled
    ) {
      const result = await settle(
        saveContributionToggle(profileId, packageId, contributionId, disabled),
        (value) => titled(packageId, value)
      );
      await invalidateExtensionState({ broadcast: result.isOk() });
      return result;
    },
  };
}
