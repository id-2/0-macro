/**
 * Wire shapes of the extension management API that `document_storage_service`
 * serves under `/extensions` (the router in `crates/extensions/src/inbound/http`,
 * schemas `Extension*` in its OpenAPI document). JSON fields are camelCase and
 * enum values snake_case. When the generated `@service-storage` client carries
 * these schemas, these hand-written types become re-exports of it.
 *
 * Identity always comes from the bearer token. Every profile id in a path or
 * query is access-checked by the service; a foreign or missing profile answers
 * 404 `not_found`.
 */

import type { HostManifest } from '@app/lib/extension-host/core/types';

/** `ExtensionErrorCode`: the management subset of contract 6.6. */
export type ExtensionErrorCode =
  | 'not_found'
  | 'forbidden'
  | 'policy_denied'
  | 'program_cannot_consent'
  | 'consent_missing'
  | 'catalog_stale'
  | 'catalog_untrusted'
  | 'unknown_package'
  | 'release_unknown'
  | 'release_revoked'
  | 'release_not_bundled'
  | 'integrity_failed'
  | 'plan_stale'
  | 'plan_expired'
  | 'idempotency_key_reused'
  | 'operation_in_progress'
  | 'too_late'
  | 'has_dependents'
  | 'not_installed'
  | 'no_previous_version'
  | 'dependency_missing'
  | 'dependency_version_out_of_range'
  | 'dependency_cycle'
  | 'conflict_declared'
  | 'capability_unknown'
  | 'capability_unavailable'
  | 'sdk_too_old'
  | 'sdk_too_new'
  | 'rox_too_old'
  | 'rox_too_new'
  | 'platform_unsupported'
  | 'invalid_input'
  | 'host_unavailable';

/** `ExtensionFailure`: the body of every non-2xx answer. */
export type ExtensionFailureDto = { code: ExtensionErrorCode };

/** `GET /extensions/catalog` query. */
export type CatalogQuery = {
  query?: string;
  category?: string;
  profileId?: string;
};

/** `ExtensionCatalogItem`. Names are message keys of the package namespace. */
export type CatalogItemDto = {
  packageId: string;
  nameKey: string;
  summaryKey: string;
  publisher: string;
  latestVersion: string;
  categories: string[];
  installedVersion: string | null;
  /** Verdict of the service on the latest release for this build. */
  compatibility: CompatibilityVerdictDto;
  /** Whether the signed index revoked the latest release. */
  revoked: boolean;
  /** Of the locally signed test bundle only, which no build contains. */
  manifest?: HostManifest | null;
};

/** `ExtensionCompatibilityVerdict`. `code` is set when `ok` is false, such as `sdk_too_new`. */
export type CompatibilityVerdictDto = { ok: boolean; code: string | null };

/** `ExtensionCatalogPage`. */
export type CatalogPageDto = {
  items: CatalogItemDto[];
  total: number;
  shown: number;
};

/** `ExtensionPermissionRequirement`. */
export type PermissionRequirementDto = {
  capability: string;
  scope: string;
  reasonKey: string;
  granted: boolean;
};

/** `ExtensionPart`. */
export type PartDto = { id: string; nameKey: string; enabled: boolean };

/** `ExtensionPackageDetail`: `GET /extensions/catalog/{package}?profileId`. */
export type PackageDetailDto = {
  item: CatalogItemDto;
  /** Newest first, at most two (lead decision 2). */
  bundledVersions: string[];
  parts: PartDto[];
  permissions: PermissionRequirementDto[];
  dependencies: string[];
};

/** `ExtensionProfileKind`. */
export type ProfileKindDto = 'personal' | 'team';

/** `ExtensionProfile`: one row of `GET /extensions/profiles`. */
export type ProfileDto = {
  profileId: string;
  kind: ProfileKindDto;
  teamId: string | null;
  name: string;
  isDefault: boolean;
  selected: boolean;
  canManage: boolean;
  revision: number;
  installs: number;
};

/** `ExtensionChangeKind`. */
export type ChangeKindDto =
  | 'install'
  | 'enable'
  | 'disable'
  | 'update'
  | 'rollback'
  | 'remove'
  | 'configure'
  | 'grant';

/** `ExtensionChange`. Unknown fields are refused with 400 `invalid_input`. */
export type ChangeDto = {
  kind: ChangeKindDto;
  packageId: string;
  version?: string | null;
  parts?: string[] | null;
  capabilities?: string[] | null;
  settings?: Record<string, unknown> | null;
  /** Seconds an `enable` lasts before it turns back (1 to 3600). */
  ttl?: number | null;
};

/** `ExtensionPlanRequest`: 1 to 16 changes. */
export type PlanRequestDto = { changes: ChangeDto[] };

/** `ExtensionRestartScope`. */
export type RestartScopeDto =
  | 'none'
  | 'client_reload'
  | 'agent_session'
  | 'computer';

/** `ExtensionPermissionDelta`. */
export type PermissionDeltaDto = {
  packageId: string;
  capability: string;
  scope: string;
};

/** `ExtensionPlanEffect` (contract 6.5). */
export type PlanEffectDto = {
  newDependencies: string[];
  dependentsAffected: string[];
  permissionsAdded: PermissionDeltaDto[];
  permissionsRemoved: PermissionDeltaDto[];
  widens: boolean;
  blastRadius: {
    profileKind: ProfileKindDto;
    membersAffected: number;
    agentsAffected: number;
    computersAffected: number;
  };
  restart: RestartScopeDto;
  removalConsequences: string[];
  policyDecisions: string[];
  blockedBy: { code: string; packageId: string }[];
};

/** `ExtensionPlan`: `POST /extensions/profiles/{profile}/plans`. */
export type PlanDto = {
  planId: string;
  profileId: string;
  digest: string;
  changes: ChangeDto[];
  effect: PlanEffectDto;
  consent: 'not_required' | 'required';
  expiresAt: string;
};

/** `ExtensionConsentRequest`. */
export type ConsentRequestDto = { digest: string };

/** `ExtensionConsentReceipt`. */
export type ConsentReceiptDto = { consentId: string; expiresAt: string };

/** `ExtensionPlanConfirmation`: body of every apply route. */
export type PlanConfirmationDto = { planId: string; digest: string };

/** `ExtensionApplication`. */
export type ApplicationDto =
  | 'applied'
  | 'restart_pending'
  | 'confirmation_required'
  | 'refused'
  | 'failed'
  | 'cancelled'
  | 'unknown';

/** `ExtensionApplyOutcome`. A repeat of the same apply returns the stored one. */
export type ApplyOutcomeDto = {
  planId: string;
  application: ApplicationDto;
  changed: boolean;
  code: string | null;
  restored: boolean | null;
  restart: RestartScopeDto;
  activeVersion: string | null;
};

/** `ExtensionPermission`: one row of `GET /extensions/profiles/{profile}/permissions`. */
export type PermissionDto = {
  installId: string;
  packageId: string;
  capability: string;
  scope: string;
  audience: string;
  grantedForVersion: string;
  grantedAt: string;
  expiresAt: string | null;
};

/** `ExtensionRevokeRequest`: 1 to 64 capabilities. */
export type RevokeRequestDto = { operationId: string; capabilities: string[] };

/** `ExtensionRevokeOutcome`. */
export type RevokeOutcomeDto = {
  operationId: string;
  revoked: string[];
  stoppedLeases: number;
  deactivatedParts: string[];
};

/** `ExtensionHealthStatus`. */
export type HealthStatusDto = 'ok' | 'degraded' | 'failed';

/** `ExtensionInstallHealth`: one row of `GET /extensions/profiles/{profile}/diagnostics`. */
export type InstallHealthDto = {
  installId: string;
  packageId: string;
  /** `installing`, `installed`, `needs_attention`, `removing`, `removed`. */
  state: string;
  enabled: boolean;
  restartPending: RestartScopeDto;
  activeVersion: string | null;
  previousVersion: string | null;
  status: HealthStatusDto;
  lastOperation: {
    operationId: string;
    phase: string;
    code: string | null;
  } | null;
  lastError: { code: string; at: string } | null;
  registrations: {
    agentTools: number;
    serverEventHandlers: number;
    backgroundTasks: number;
    executorAdapters: number;
  };
  leases: { active: number; cleanupDue: number };
};

/** `GET /extensions/profiles/{profile}/audit` query. */
export type AuditQuery = {
  cursor?: string;
  limit?: number;
  packageId?: string;
};

/** `ExtensionAuditEntry`. */
export type AuditEntryDto = {
  id: string;
  occurredAt: string;
  correlationId: string | null;
  operationId: string | null;
  actorId: string | null;
  installId: string | null;
  packageId: string | null;
  version: string | null;
  action: string;
  decision: string;
  resultCode: string | null;
};

/** `ExtensionAuditPage`. */
export type AuditPageDto = {
  entries: AuditEntryDto[];
  nextCursor: string | null;
};

/** `ExtensionEffectiveIdentity`: identity context of `GET /extensions/effective`. */
export type EffectiveIdentityDto = {
  userId: string;
  teamId: string | null;
  profileId: string;
};

/** `ExtensionEffectivePackage`: one active install row of `GET /extensions/effective`. */
export type EffectivePackageDto = {
  id: string;
  version: string;
  installId: string;
  profileId: string;
  grantedCapabilities: string[];
  enabledParts?: string[] | null;
  /** End of a temporary enable; absent when the package stays on. */
  expiresAt?: string | null;
  /** Whether an agent turned it on for a time. */
  enabledByAgent?: boolean;
};

/** `ExtensionEffectiveSet`: `GET /extensions/effective` (contract 6.2 & 6.5). */
export type EffectiveSetDto = {
  identity: EffectiveIdentityDto;
  packages: EffectivePackageDto[];
  /** `<slot>[:<qualifier>]` to `<package id>/<contribution id>`; absent on older servers. */
  slotHolders?: Record<string, string>;
  /** The caller's safe mode record; when set, `packages` is empty. */
  safeMode?: SafeModeDto;
};

/** `ExtensionTestBundle`: web code of the locally signed test bundle. */
export type TestBundleDto = {
  packageId: string;
  version: string;
  /** The server decoded it against the manifest schema. */
  manifest: HostManifest;
  workerSource: string;
  workerSha256: string;
};

/** Why safe mode is on. */
export type SafeModeReason = 'manual' | 'launch' | 'crash_loop' | 'agent';

/** An active safe mode record. */
export type SafeModeDto = {
  reason: SafeModeReason;
  deviceId?: string;
  /** Package ids whose load was cut. */
  suspects: string[];
  enteredAt: string;
};

/** Body of `POST /safe-mode`; `agent` is for program callers only. */
export type SafeModeEnterDto = {
  reason: Exclude<SafeModeReason, 'agent'>;
  deviceId?: string;
  suspects?: string[];
};

/** Answer of the safe mode routes. */
export type SafeModeStateDto = { safeMode?: SafeModeDto };

/** The six apply routes, one per change kind that has one. */
export const APPLY_ROUTES = [
  'install',
  'enable',
  'disable',
  'update',
  'rollback',
  'remove',
] as const;
export type ApplyRoute = (typeof APPLY_ROUTES)[number];
