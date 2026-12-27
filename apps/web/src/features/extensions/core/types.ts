/**
 * Vocabulary of the Extensions surface. Field names follow the extension
 * contract v0.1 (manifest, signed index, profile state, plan). Text that a
 * package ships is `LocalizedText`; the surface picks the interface language,
 * then English.
 */

/** Text shipped by a package or the catalog index, by language code. */
export type LocalizedText = { en: string } & Partial<Record<string, string>>;

export const EXTENSION_PLATFORMS = [
  'web',
  'macos',
  'windows',
  'linux',
  'ios',
  'android',
] as const;
export type ExtensionPlatform = (typeof EXTENSION_PLATFORMS)[number];

/** Highest access a package asks for; the service computes it from its permissions. */
export const ACCESS_LEVELS = [
  'read',
  'write',
  'external',
  'process',
  'computer',
] as const;
export type AccessLevel = (typeof ACCESS_LEVELS)[number];

export type PlatformSupport = {
  platform: ExtensionPlatform;
  support: 'full' | 'partial' | 'none';
  note?: LocalizedText;
};

/** One permission a package declares in its manifest. */
export type PermissionSpec = {
  /** Closed capability id, such as `tasks.read`. */
  capability: string;
  /** Human name of the capability, from the catalog. */
  title: LocalizedText;
  access: 'read' | 'write';
  scope: string;
  /** Hosts, tool or object types the manifest names for the scope. */
  scopeNames?: string[];
  required: boolean;
  /** Why the package needs it; shown beside the permission. */
  reason: LocalizedText;
};

export type GrantStatus = 'granted' | 'denied' | 'revoked' | 'pending';

export type PermissionGrant = {
  capability: string;
  scope: string;
  status: GrantStatus;
};

export type ConnectionSpec = {
  id: string;
  title: LocalizedText;
  required: boolean;
  reason: LocalizedText;
};

export type DependencySpec = {
  id: string;
  /** The package's display name, when this build carries its manifest. */
  name?: string;
  range: string;
  optional: boolean;
};

export type SourceKind = 'adaptation' | 'clean-room' | 'original';

/** Card data of one package: manifest plus curated index fields. */
export type ExtensionListing = {
  id: string;
  displayName: LocalizedText;
  task: LocalizedText;
  example: LocalizedText;
  version: string;
  categories: string[];
  capabilities: LocalizedText[];
  platforms: PlatformSupport[];
  publisher: { id: string; name: string; verified: boolean };
  source: { kind: SourceKind; upstreamName?: string; upstreamUrl?: string };
  license: string;
  permissions: PermissionSpec[];
  connections: ConnectionSpec[];
  dependencies: DependencySpec[];
  access: AccessLevel;
  /** The service's compatibility verdict for this Rox build. */
  compat: {
    ok: boolean;
    reason?: LocalizedText;
    /** Rox versions the release declares. */
    range?: { min: string; below: string };
  };
  firstRun?: { label: LocalizedText };
  /** Present when the signed index revoked the listed release. */
  revocation?: { reason: LocalizedText };
};

export type HealthStatus = 'ok' | 'degraded' | 'failed';

export type CrashReportSummary = {
  contributionId: string;
  errorMessage: string;
  occurredAt: string;
};

export type DependencyEdge = {
  toPackage: string;
  optional: boolean;
  satisfied: boolean;
};

export type SlotHolderEntry = {
  holderKey: string;
  slotId: string;
  qualifier: string;
  winner: string | null;
  candidates: string[];
  /** Display names of the winner and candidates, by package id. */
  names?: Record<string, string>;
  choice: string;
};

export type ExtensionPack = {
  id: string;
  name: string;
  description: string;
  packages: string[];
  /** Display names, by package id. */
  names?: Record<string, string>;
};

export type ActiveTheme = {
  packageId: string;
  themeId: string;
  tokens: Record<string, string>;
  updatedAt: string;
};

export type ContributionToggle = {
  contributionId: string;
  /** The part's name from the manifest, when it has one. */
  title?: string;
  disabled: boolean;
  updatedAt: string;
};

/** State of a package in one profile, as the management service reports it. */
export type InstallState = {
  installed: boolean;
  enabled: boolean;
  activeVersion: string | null;
  previousVersion: string | null;
  /** The previous release is in this build and not revoked. */
  canRollback: boolean;
  restartPending: { reason: string } | null;
  health: {
    status: HealthStatus;
    savedState?: string;
    activationState?: string;
    activationMs?: number;
    chunkBytes?: number;
    lastCrashReport?: CrashReportSummary;
    dependencyEdges?: DependencyEdge[];
    code?: string;
    message?: LocalizedText;
    checkedAt?: string;
  };
  update: { version: string; compatible: boolean; widens: boolean } | null;
  policy: { allowed: boolean; reason?: LocalizedText };
  grants: PermissionGrant[];
  /** Required connections that are not set up yet. */
  missingConnections: string[];
  lastOperation?: { operationId: string; status: string };
};

/** A catalog row: listing plus its state in the selected profile. */
export type ExtensionSummary = {
  listing: ExtensionListing;
  state: InstallState | null;
};

export type ExtensionRelease = {
  version: string;
  publishedAt: string;
  changes?: LocalizedText;
  contentHash: string;
  revoked: boolean;
};

export type ExtensionDetails = ExtensionSummary & {
  releases: ExtensionRelease[];
  verification: { status: 'verified' | 'unverified'; signer?: string };
};

export type ExtensionProfile = {
  id: string;
  name: string;
  kind: 'personal' | 'team';
  isDefault: boolean;
  /** Installed extensions, whether on or off. */
  installedCount: number;
};

export type ProfileList = {
  /** The profile the person's sessions use now. */
  selectedId: string;
  profiles: ExtensionProfile[];
};

export const CHANGE_KINDS = [
  'install',
  'enable',
  'disable',
  'update',
  'rollback',
  'remove',
] as const;
export type ChangeKind = (typeof CHANGE_KINDS)[number];

export type Change = {
  kind: ChangeKind;
  packageId: string;
  version?: string;
  /** Seconds an `enable` lasts before it turns back. */
  ttl?: number;
  /** For the `install` of a bot template: what its texts and schedules are written in. */
  bot?: { locale: 'en' | 'ru'; timezone: string };
};

/** What a person confirms before a template becomes their bot. */
export type BotPreview = {
  name: string;
  description: string;
  /** The tag it asks for; the bot gets a suffix when the tag is taken. */
  handle: string;
  connections: { app: string; connected: boolean }[];
  automations: { id: string; name: string; missingConnections: string[] }[];
};

/** The service's plan for one change set. The client computes none of it. */
export type Plan = {
  planId: string;
  /** The profile the plan targets; consent and apply address it. */
  profileId: string;
  digest: string;
  changes: Change[];
  /** `required` when the plan widens permissions or adds a dependency. */
  consent: 'required' | 'not_required';
  expiresAt: string;
  effect: {
    /** Display names, or ids for packages this build doesn't carry. */
    newDependencies: string[];
    permissionsAdded: PermissionSpec[];
    permissionsRemoved: PermissionSpec[];
    widens: boolean;
    agentsAffected: number;
    restart: 'none' | 'pending';
    /** Settings and package data stay after disable or remove. */
    dataKept: boolean;
    blockedBy: { code: string; message?: LocalizedText }[];
    /** The bot apply creates, when the change installs a bot template. */
    bot?: BotPreview;
  };
};

export type ApplyOutcome = {
  application:
    | 'applied'
    | 'restart_pending'
    | 'refused'
    | 'failed'
    | 'cancelled'
    | 'unknown';
  code?: string;
  /** For `failed`: the previous version was restored. */
  restored?: boolean;
  activeVersion?: string;
  /** The bot the install created. */
  botId?: string;
};

/** A failed request: the contract's error code, or `unreachable`. */
export type ExtensionFailure = {
  code: string;
  /** Sending the same request again may succeed. */
  retryable: boolean;
};
