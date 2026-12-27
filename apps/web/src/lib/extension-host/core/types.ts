/**
 * Host vocabulary for built-in extensions (contract v0.1, sections 4 and 10).
 *
 * Pure types: no Solid, no JSX, no app imports. Manifest and author types come
 * from `@rox-one/extension-sdk` (packages/extension-sdk), whose manifest
 * types are the specta output of the Rust crate `extension_manifest`. This
 * file restates none of them; it adds only host runtime types.
 */
import type {
  Capability,
  Contribution_Deserialize,
  ExtensionManifest_Deserialize,
  ContributionKind as SdkContributionKind,
  ExtensionModule as SdkExtensionModule,
  ObjectRef as SdkObjectRef,
  ObjectType as SdkObjectType,
  PackageId as SdkPackageId,
  Platform as SdkPlatform,
} from '@rox-one/extension-sdk';

export type {
  Capability,
  ChatCardProps,
  ComponentProps,
  Host,
  HostEvent,
} from '@rox-one/extension-sdk';

/** Permanent package id, for example `rox.team-tasks`. */
export type PackageId = SdkPackageId;

/** Package-local contribution id (`^[a-z][a-z0-9-]{0,46}[a-z0-9]$`). */
export type ContributionId = string;

export type Platform = SdkPlatform;

/** Closed list from contract 4.2. */
export type ObjectType = SdkObjectType;

/** Every contribution kind the manifest declares. The host keeps one registry per kind. */
export const CONTRIBUTION_KINDS = [
  'panel',
  'objectAction',
  'command',
  'settingsPage',
  'chatCard',
  'eventHandler',
  'agentTool',
  'backgroundTask',
  'executorAdapter',
  'beforeToolCallAdvisor',
  'styleSlot',
  'sidebarGroup',
  'slot',
  'contentTransform',
  'composerSource',
  'documentProvider',
  'agentSkill',
  'agentInstructions',
  'mcpServer',
  'theme',
] as const satisfies readonly SdkContributionKind[];

export type ContributionKind = (typeof CONTRIBUTION_KINDS)[number];

// The list above names every SDK kind: this line fails to compile otherwise.
const _everyKindListed: Record<SdkContributionKind, true> = Object.fromEntries(
  CONTRIBUTION_KINDS.map((kind) => [kind, true])
) as Record<ContributionKind, true>;
void _everyKindListed;

/**
 * Closed list of in-tab topics. Server events never reach this bus. Every
 * name matches the manifest's `EventName` rule `^[a-z][a-z-]*\.[a-z][a-z-]*$`
 * (contract 11); `host.test.tsx` checks it.
 */
export type HostEventMap = {
  'notification.received': { notificationId: string; entityId?: string };
  'object.opened': { type: ObjectType; id: string };
  'session.updated': { sessionId: string; status: string };
};

export type HostEventTopic = keyof HostEventMap;

/** The manifest's `EventName` pattern (P2 `ids.rs`). */
export const EVENT_NAME_PATTERN = /^[a-z][a-z-]*\.[a-z][a-z-]*$/;

export const HOST_EVENT_TOPICS: readonly HostEventTopic[] = [
  'notification.received',
  'object.opened',
  'session.updated',
];

/** One declared contribution as `rox-extension.json` holds it. */
export type Contribution = Contribution_Deserialize;

export type ContributionOf<K extends ContributionKind> = Extract<
  Contribution,
  { kind: K }
>;

/**
 * The part of `rox-extension.json` the web bundle carries as data. The
 * Extensions surface reads `publisher`, `display`, `listing`, `parts`,
 * `dependencies`, `license` and `source` from it; the host reads the rest.
 */
export type HostManifest = Pick<
  ExtensionManifest_Deserialize,
  | 'manifestVersion'
  | 'id'
  | 'publisher'
  | 'version'
  | 'display'
  | 'listing'
  | 'compatibility'
  | 'platforms'
  | 'locales'
  | 'activation'
  | 'parts'
  | 'contributions'
  | 'permissions'
  | 'dependencies'
  | 'settings'
  | 'license'
  | 'source'
  | 'limits'
>;

/** Manifest field names `HostManifest` keeps. The entry generator copies exactly these. */
export const HOST_MANIFEST_FIELDS = [
  'manifestVersion',
  'id',
  'publisher',
  'version',
  'display',
  'listing',
  'compatibility',
  'platforms',
  'locales',
  'activation',
  'parts',
  'contributions',
  'permissions',
  'dependencies',
  'settings',
  'license',
  'source',
  'limits',
] as const satisfies readonly (keyof HostManifest)[];

/** Default export of `apps/web/src/extensions/<id>/index.ts`, built by `defineExtension`. */
export type ExtensionModule = SdkExtensionModule;

/** One row of `entries.generated.ts` or a dynamically registered runtime entry. */
export type ExtensionEntry = {
  id: PackageId;
  version: string;
  load: (options?: {
    signal?: AbortSignal;
  }) => Promise<{ default: ExtensionModule }>;
};

/** Runtime registration of an external extension release with its manifest. */
export type RuntimeExtensionEntry = ExtensionEntry & {
  readonly manifest?: HostManifest;
};

/** A workspace object reference the host mints. Packages never build one from an id. */
export type ObjectRef<T extends SdkObjectType = SdkObjectType> =
  SdkObjectRef<T>;

export type ExtensionRuntimeState =
  | 'disabled'
  | 'enabled'
  | 'loading'
  | 'active'
  | 'deactivating'
  | 'failed'
  | 'suspended';

export type ExtensionErrorCode =
  | 'ENTRY_MISSING'
  | 'CHUNK_LOAD_FAILED'
  | 'ACTIVATE_THREW'
  | 'ACTIVATE_TIMEOUT'
  | 'CONTRACT_VIOLATION'
  | 'HANDLER_THREW'
  | 'HANDLER_TIMEOUT'
  | 'RENDER_THREW'
  | 'PERMISSION_DENIED'
  | 'PLATFORM_UNSUPPORTED'
  | 'DISPOSE_THREW';

export type DeactivationReason =
  | 'disabled'
  | 'permission-revoked'
  | 'profile-switched'
  | 'updated'
  | 'error-limit';

/**
 * Live registrations of one package in this tab: the SDK's per-kind counts
 * plus the disposers its scopes still hold. Every value is 0 after disable.
 */
export type RegistrationCounts = Record<ContributionKind, number> & {
  disposers: number;
};

export type ExtensionHealth = {
  id: PackageId;
  version: string;
  state: ExtensionRuntimeState;
  chunkLoaded: boolean;
  activationMs?: number;
  registrations: RegistrationCounts;
  errorCount: number;
  /** Stable code only. No message text, no document content. */
  lastErrorCode?: ExtensionErrorCode;
  /** The active version has no row in this build: a reload is needed. */
  restartPending: boolean;
};

/** One enabled package of the effective set (computed by the management service). */
export type EnabledPackage = {
  id: PackageId;
  version: string;
  /** `extension_installs.id`; the SDK's `ActivationContext.installId`. */
  installId: string;
  grantedCapabilities: readonly Capability[];
  /** Enabled part ids; `undefined` enables every part declared by the manifest. */
  enabledParts?: readonly string[];
};

export type ProfileIdentity = {
  userId: string;
  teamId: string | undefined;
  profileId: string;
};

export type EffectiveSet = {
  identity: ProfileIdentity;
  packages: readonly EnabledPackage[];
  /**
   * Holder of each exclusive slot the service picked:
   * `<slot>[:<qualifier>]` to `<package id>/<contribution id>`. A place
   * without an entry shows its built-in view.
   */
  slotHolders?: Readonly<Record<string, string>>;
};
