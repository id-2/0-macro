export type AccountScopeKind = 'personal' | 'team';

export type TeamSummary = {
  id: string;
  name: string;
  handle: string;
  role: 'owner' | 'admin' | 'member';
};

export type AccountIdentity = {
  accountId: string;
  displayName: string;
  handle: string;
  externalSignInEmail: string;
  avatarUrl?: string;
  teams: TeamSummary[];
};

export type MailProvisionStatus =
  | 'reserved'
  | 'inbound_ready_outbound_pending'
  | 'send_ready'
  | 'setup_required';

export type ProvisioningDelayNotice = {
  reason: string;
  referenceCode: string;
};

export type StoragePersonalSnapshot = {
  quotaBytes: number;
  usedPersonalBytes: number;
  trashBytes: number;
  uploadReserveBytes: number;
  teamUsedFromMyShareBytes: number;
  freeBytes: number;
  pilotPoolNote: boolean;
  consentedCapBytes: number;
  teamBaseQuotaBytes: number;
  teamOtherMembersContributionBytes: number;
  teamCurrentUsedBytes: number;
  largeFiles: ReadonlyArray<{
    id: string;
    name: string;
    sizeBytes: number;
    updatedAt: string;
  }>;
  trashItemsCount: number;
};

export type PublicPoolQuotaItem = {
  familyLabel: string;
  unit: string;
  windowKind: string;
  limitAmount: number;
  usedAmount: number;
  remainingAmount: number;
  resetAt: string | null;
  fallbackActive: boolean;
};

/** Safe user-facing quota projection from GET /account/quotas (never leaks upstream details). */
export type AccountQuotasSnapshot = {
  aiPaused: boolean;
  freeFallbackEnabled: boolean;
  freeFallbackModels: string[];
  anyFallbackActive: boolean;
  pools: PublicPoolQuotaItem[];
};

export type OverviewSnapshot = {
  accountId: string;
  displayName: string;
  handle: string;
  roxEmail: string;
  profileVisibility: 'private' | 'public';
  passkeyCount: number;
  mailStatus: MailProvisionStatus;
  storage: Pick<
    StoragePersonalSnapshot,
    | 'quotaBytes'
    | 'usedPersonalBytes'
    | 'teamUsedFromMyShareBytes'
    | 'freeBytes'
    | 'pilotPoolNote'
  >;
  inferenceKeySummary:
    | { state: 'ready_to_claim'; keyId: string }
    | { state: 'active'; activeCount: number }
    | { state: 'not_configured' };
  nextResetAt: string | null;
  delayNotice?: ProvisioningDelayNotice;
  needsSetup: boolean;
  publicBio?: string;
  showRoxEmail: boolean;
};

export type DmPolicy = 'everyone' | 'requests' | 'friends' | 'nobody';

export type ProfilePrivacySnapshot = {
  accountId: string;
  displayName: string;
  handle: string;
  roxEmail: string;
  avatarUrl?: string;
  bio: string;
  links: string[];
  visibility: 'private' | 'public';
  showRoxEmail: boolean;
  allowIndexing: boolean;
  publishedChannels: ReadonlyArray<{
    id: string;
    name: string;
    slug: string;
    published: boolean;
  }>;
  dmPolicy: DmPolicy;
};

export type PasskeyItem = {
  id: string;
  name: string;
  createdAt: string;
  lastUsedAt: string | null;
  deviceHint?: string;
};

export type ActiveSessionItem = {
  id: string;
  deviceLabel: string;
  locationHint: string;
  lastActiveAt: string;
  current: boolean;
};

export type SecurityDevicesSnapshot = {
  accountId: string;
  externalSignInEmail: string;
  passkeys: PasskeyItem[];
  sessions: ActiveSessionItem[];
};

export type RoxMailSnapshot = {
  accountId: string;
  roxAddress: string;
  inboundStatus: 'working' | 'reserved' | 'setup_required';
  outboundStatus: 'working' | 'configuring' | 'setup_required';
  forwardingOnly: boolean;
  externalInboxes: ReadonlyArray<{
    id: string;
    provider: 'GMAIL' | 'OUTLOOK';
    address: string;
    status: 'connected' | 'needs_reauth' | 'error';
  }>;
  primarySender: string;
  errorReferenceCode?: string;
};

export type InferenceKeyStatus =
  | 'ready_to_claim'
  | 'active'
  | 'revoked'
  | 'rotated';

/** Metadata-only representation of an inference key. Never holds a secret. */
export type InferenceKeyMetadata = {
  id: string;
  name: string;
  prefix: string;
  lastFour: string;
  status: InferenceKeyStatus;
  limitLabel: string;
  lastUsedAt: string | null;
  createdAt: string;
};

export type InferenceConnectionTestResult =
  | { kind: 'ok'; estimatedCost: string; latencyMs: number }
  | { kind: 'paid_access_not_configured' }
  | { kind: 'error'; message: string; referenceCode: string };

export type InferenceUsageState =
  | { kind: 'loading' }
  | { kind: 'disabled' }
  | { kind: 'unavailable'; referenceCode: string }
  | { kind: 'error'; referenceCode: string; message: string }
  | {
      kind: 'zero';
      currency: string;
      timezone: string;
      updatedAt: string;
      balanceFormatted: string;
      keys: ReadonlyArray<{ id: string; label: string; revoked?: boolean }>;
      models: readonly string[];
    }
  | {
      kind: 'ready';
      currency: string;
      timezone: string;
      updatedAt: string;
      balanceFormatted: string;
      totalCostFormatted: string;
      inputTokens: number;
      cachedTokens: number;
      outputTokens: number;
      errorCount: number;
      medianLatencyMs: number | null;
      p95LatencyMs: number | null;
      keys: ReadonlyArray<{ id: string; label: string; revoked?: boolean }>;
      models: readonly string[];
      rows: ReadonlyArray<{
        date: string;
        keyId: string;
        keyLabel: string;
        model: string;
        inputTokens: number;
        cachedTokens: number;
        outputTokens: number;
        cost: string;
        errors: number;
        medianLatencyMs: number | null;
        p95LatencyMs: number | null;
      }>;
    };

export type TeamJoinApplication = {
  id: string;
  handle: string;
  displayName: string;
  requestedAt: string;
  note?: string;
};

/**
 * Team Workspace projection. Deliberately omits all member personal files,
 * personal inference keys, personal inference usage, and personal notes.
 */
export type TeamWorkspaceSnapshot = {
  teamId: string;
  teamName: string;
  handle: string;
  viewerRole: 'owner' | 'admin' | 'member';
  visibility: 'private' | 'public';
  publishedChannels: ReadonlyArray<{
    id: string;
    name: string;
    slug: string;
  }>;
  inviteCode: string;
  applications: TeamJoinApplication[];
  sharedDrive: {
    baseQuotaBytes: number;
    totalMemberContributionBytes: number;
    contributorCount: number;
    usedBytes: number;
    freeBytes: number;
    deficitBytes: number;
  };
};

export type ContactTab =
  | 'all'
  | 'friends'
  | 'requests'
  | 'following'
  | 'blocked';

export type ContactRelationship =
  | 'none'
  | 'friend'
  | 'incoming_request'
  | 'outgoing_request'
  | 'following'
  | 'blocked';

/**
 * Contact entry shown in the Contacts directory.
 * Never carries external sign-in email.
 */
export type ContactItem = {
  id: string;
  handle: string;
  displayName: string;
  roxEmail?: string;
  showRoxEmail: boolean;
  relationship: ContactRelationship;
  favorite: boolean;
  /** Strictly private to the signed-in owner; never visible to team admins. */
  personalNote: string;
  /** Strictly private to the signed-in owner; never visible to team admins. */
  personalTags: string[];
};

export const PERSONAL_QUOTA_1TB_BYTES = 1024 * 1024 * 1024 * 1024;
export const TEAM_BASE_QUOTA_10GB_BYTES = 10 * 1024 * 1024 * 1024;
export const ROX_INFERENCE_BASE_URL = 'https://api.rox.one/v1';

/** Formats byte counts into compact human-readable units. */
/** Decimal units, like the plan quotas: 1 TB is 1,000,000,000,000 bytes. */
export function formatBytes(bytes: number, locale = 'ru'): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—';
  const units = locale.startsWith('ru')
    ? ['Б', 'КБ', 'МБ', 'ГБ', 'ТБ']
    : ['B', 'KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let idx = 0;
  while (value >= 1000 && idx < units.length - 1) {
    value /= 1000;
    idx += 1;
  }
  const formatted = new Intl.NumberFormat(locale, {
    maximumFractionDigits: idx === 0 ? 0 : value >= 10 ? 1 : 2,
    useGrouping: false,
  }).format(value);
  return `${formatted} ${units[idx]}`;
}

/** Validates that a profile link uses https:// and has a hostname. */
export function isSafeProfileUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw.trim());
    return parsed.protocol === 'https:' && parsed.hostname.length > 0;
  } catch {
    return false;
  }
}

/**
 * Strips any accidental external login email or private fields from raw
 * contact payloads before rendering.
 */
export function projectSafeContact(
  raw: ContactItem & { externalSignInEmail?: string; email?: string }
): ContactItem {
  return {
    id: raw.id,
    handle: raw.handle,
    displayName: raw.displayName,
    roxEmail: raw.showRoxEmail ? raw.roxEmail : undefined,
    showRoxEmail: raw.showRoxEmail,
    relationship: raw.relationship,
    favorite: raw.favorite,
    personalNote: raw.personalNote,
    personalTags: [...raw.personalTags],
  };
}

/**
 * Strips any accidental personal member data from a raw team workspace object
 * so a Team Admin UI can never receive or render personal files, keys, spend,
 * or personal notes.
 */
export function projectSafeTeamWorkspace(
  raw: TeamWorkspaceSnapshot & Record<string, unknown>
): TeamWorkspaceSnapshot {
  return {
    teamId: raw.teamId,
    teamName: raw.teamName,
    handle: raw.handle,
    viewerRole: raw.viewerRole,
    visibility: raw.visibility,
    publishedChannels: raw.publishedChannels.map((ch) => ({
      id: ch.id,
      name: ch.name,
      slug: ch.slug,
    })),
    inviteCode: raw.inviteCode,
    applications: raw.applications.map((app) => ({
      id: app.id,
      handle: app.handle,
      displayName: app.displayName,
      requestedAt: app.requestedAt,
      note: app.note,
    })),
    sharedDrive: {
      baseQuotaBytes: raw.sharedDrive.baseQuotaBytes,
      totalMemberContributionBytes:
        raw.sharedDrive.totalMemberContributionBytes,
      contributorCount: raw.sharedDrive.contributorCount,
      usedBytes: raw.sharedDrive.usedBytes,
      freeBytes: raw.sharedDrive.freeBytes,
      deficitBytes: raw.sharedDrive.deficitBytes,
    },
  };
}

/**
 * Builds a sanitized CSV or JSON usage export guaranteed to exclude secrets
 * and prompts.
 */
export function buildSafeUsageExport(
  usage: Extract<InferenceUsageState, { kind: 'ready' }>,
  format: 'csv' | 'json'
): string {
  const safeRows = usage.rows.map((row) => ({
    date: row.date,
    keyId: row.keyId,
    keyLabel: row.keyLabel,
    model: row.model,
    inputTokens: row.inputTokens,
    cachedTokens: row.cachedTokens,
    outputTokens: row.outputTokens,
    cost: row.cost,
    errors: row.errors,
    medianLatencyMs: row.medianLatencyMs,
    p95LatencyMs: row.p95LatencyMs,
  }));

  if (format === 'json') {
    return JSON.stringify(
      {
        currency: usage.currency,
        timezone: usage.timezone,
        updatedAt: usage.updatedAt,
        balance: usage.balanceFormatted,
        totalCost: usage.totalCostFormatted,
        rows: safeRows,
      },
      null,
      2
    );
  }

  const header = [
    'date',
    'key_id',
    'key_label',
    'model',
    'input_tokens',
    'cached_tokens',
    'output_tokens',
    'cost',
    'errors',
    'median_latency_ms',
    'p95_latency_ms',
  ].join(',');

  const escapeCsv = (val: string | number | null) => {
    if (val === null) return '';
    const str = String(val);
    return /[",\n]/.test(str) ? `"${str.replace(/"/g, '""')}"` : str;
  };

  const lines = safeRows.map((row) =>
    [
      row.date,
      row.keyId,
      row.keyLabel,
      row.model,
      row.inputTokens,
      row.cachedTokens,
      row.outputTokens,
      row.cost,
      row.errors,
      row.medianLatencyMs,
      row.p95LatencyMs,
    ]
      .map(escapeCsv)
      .join(',')
  );

  return [header, ...lines].join('\n');
}
