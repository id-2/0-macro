import { SERVER_HOSTS } from '@core/constant/servers';
import { platformFetch } from '@core/util/platformFetch';
import type {
  AccountQuotasSnapshot,
  AccountScopeKind,
  ContactItem,
  ContactRelationship,
  DmPolicy,
  InferenceConnectionTestResult,
  InferenceKeyMetadata,
  InferenceKeyStatus,
  InferenceUsageState,
  OverviewSnapshot,
  PasskeyItem,
  ProfilePrivacySnapshot,
  RoxMailSnapshot,
  SecurityDevicesSnapshot,
  StoragePersonalSnapshot,
  TeamWorkspaceSnapshot,
} from './types';
import { projectSafeContact, projectSafeTeamWorkspace } from './types';

export type ScopeRequestContext = {
  accountId: string;
  scopeKind: AccountScopeKind;
  teamId?: string;
  signal: AbortSignal;
};

export type RoxAccountClient = {
  fetchOverview: (ctx: ScopeRequestContext) => Promise<OverviewSnapshot>;
  fetchAccountQuotas?: (
    ctx: ScopeRequestContext
  ) => Promise<AccountQuotasSnapshot>;
  retryProvisioning: (ctx: ScopeRequestContext) => Promise<OverviewSnapshot>;
  fetchProfilePrivacy: (
    ctx: ScopeRequestContext
  ) => Promise<ProfilePrivacySnapshot>;
  updateProfilePrivacy: (
    ctx: ScopeRequestContext,
    patch: Partial<{
      displayName: string;
      bio: string;
      links: string[];
      visibility: 'private' | 'public';
      showRoxEmail: boolean;
      allowIndexing: boolean;
      dmPolicy: DmPolicy;
    }>
  ) => Promise<ProfilePrivacySnapshot>;
  fetchSecurityDevices: (
    ctx: ScopeRequestContext
  ) => Promise<SecurityDevicesSnapshot>;
  addPasskey: (ctx: ScopeRequestContext, name: string) => Promise<PasskeyItem>;
  renamePasskey: (
    ctx: ScopeRequestContext,
    passkeyId: string,
    name: string
  ) => Promise<void>;
  revokePasskey: (ctx: ScopeRequestContext, passkeyId: string) => Promise<void>;
  revokeSession: (ctx: ScopeRequestContext, sessionId: string) => Promise<void>;
  revokeOtherSessions: (ctx: ScopeRequestContext) => Promise<void>;
  fetchRoxMail: (ctx: ScopeRequestContext) => Promise<RoxMailSnapshot>;
  setPrimarySender: (
    ctx: ScopeRequestContext,
    address: string
  ) => Promise<RoxMailSnapshot>;
  retryRoxMail: (ctx: ScopeRequestContext) => Promise<RoxMailSnapshot>;
  fetchStorage: (ctx: ScopeRequestContext) => Promise<StoragePersonalSnapshot>;
  updateStorageContribution: (
    ctx: ScopeRequestContext,
    consentedCapBytes: number
  ) => Promise<StoragePersonalSnapshot>;
  emptyTrash: (ctx: ScopeRequestContext) => Promise<StoragePersonalSnapshot>;
  fetchInferenceKeys: (
    ctx: ScopeRequestContext
  ) => Promise<InferenceKeyMetadata[]>;
  createInferenceKey: (
    ctx: ScopeRequestContext,
    name: string
  ) => Promise<InferenceKeyMetadata>;
  /**
   * Calls `POST /auth/account/inference/keys/{id}/claim` with `no-store`.
   * The returned plaintext secret is ephemeral and must never be persisted.
   */
  claimInferenceKey: (
    ctx: ScopeRequestContext,
    keyId: string
  ) => Promise<{ secret: string; key: InferenceKeyMetadata }>;
  rotateInferenceKey: (
    ctx: ScopeRequestContext,
    keyId: string
  ) => Promise<InferenceKeyMetadata>;
  revokeInferenceKey: (
    ctx: ScopeRequestContext,
    keyId: string
  ) => Promise<void>;
  testInferenceConnection: (
    ctx: ScopeRequestContext,
    keyId: string
  ) => Promise<InferenceConnectionTestResult>;
  fetchInferenceUsage: (
    ctx: ScopeRequestContext,
    params: { period: '7d' | '30d'; keyId?: string; model?: string }
  ) => Promise<InferenceUsageState>;
  fetchTeamWorkspace: (
    ctx: ScopeRequestContext
  ) => Promise<TeamWorkspaceSnapshot | null>;
  createTeam: (
    ctx: ScopeRequestContext,
    input: { name: string; handle: string }
  ) => Promise<TeamWorkspaceSnapshot>;
  joinTeam: (
    ctx: ScopeRequestContext,
    inviteInput: string
  ) => Promise<TeamWorkspaceSnapshot>;
  reviewJoinApplication: (
    ctx: ScopeRequestContext,
    applicationId: string,
    decision: 'approve' | 'reject'
  ) => Promise<TeamWorkspaceSnapshot>;
  fetchContacts: (
    ctx: ScopeRequestContext,
    query: string
  ) => Promise<ContactItem[]>;
  updateContactPersonalData: (
    ctx: ScopeRequestContext,
    contactId: string,
    patch: {
      personalNote?: string;
      personalTags?: string[];
      favorite?: boolean;
    }
  ) => Promise<ContactItem>;
  updateContactRelationship: (
    ctx: ScopeRequestContext,
    contactId: string,
    action:
      | 'add_friend'
      | 'accept_friend'
      | 'remove_friend'
      | 'block'
      | 'unblock'
  ) => Promise<ContactItem>;
  reportContact: (
    ctx: ScopeRequestContext,
    contactId: string,
    reason: string
  ) => Promise<void>;
};

function authUrl(path: string): string {
  return `${SERVER_HOSTS['auth-service']}${path}`;
}

function contactsUrl(path: string): string {
  return `${SERVER_HOSTS.contacts}${path}`;
}

function makeRefCode(prefix = 'ROX'): string {
  return `${prefix}-${Date.now().toString(36).toUpperCase()}`;
}

type FetchJsonError = Error & {
  status?: number;
  code?: string;
  referenceCode?: string;
};

async function fetchJson<T>(
  url: string,
  init: RequestInit & { signal: AbortSignal }
): Promise<T> {
  const response = await platformFetch(url, {
    ...init,
    cache: 'no-store',
  });
  if (!response.ok) {
    let refCode = makeRefCode('HTTP');
    let message = `Request failed (${response.status})`;
    let code: string | undefined;
    try {
      const err = (await response.json()) as {
        code?: string;
        error?: string;
        message?: string;
        referenceCode?: string;
      };
      if (err.referenceCode) refCode = err.referenceCode;
      if (err.code) code = err.code;
      else if (err.error) code = err.error;
      if (err.message) message = err.message;
    } catch {
      // keep fallback error details
    }
    const error = new Error(message) as FetchJsonError;
    error.status = response.status;
    error.code = code;
    error.referenceCode = refCode;
    throw error;
  }
  if (response.status === 204) {
    return undefined as T;
  }
  return (await response.json()) as T;
}

type WireRoxKeyLimits = {
  rpm?: number | null;
  tpm?: number | null;
  maxConcurrency?: number | null;
  budgetMicroUsd?: number | null;
  allowedModels?: string[] | null;
  allowedRoutes?: string[] | null;
};

type WireInferenceKeyMetadata = {
  id?: string;
  keyId?: string;
  name?: string;
  slot?: string | null;
  prefix?: string;
  keyPrefix?: string;
  lastFour?: string;
  keyLast4?: string;
  status?: string;
  claimable?: boolean;
  limitLabel?: string;
  limits?: WireRoxKeyLimits | null;
  lastUsedAt?: string | null;
  createdAt?: string;
};

type WireRoxKeyOperationStatus = {
  operationId: string;
  userId?: string;
  slot?: string;
  state: string;
  keyId?: string | null;
  keyPrefix: string;
  keyLast4: string;
  envelopeExpiresAt?: string;
  claimedAt?: string | null;
};

type WireAccountInferenceUsageReport = {
  billingDomain?: string;
  paidAccessConfigured: boolean;
  statusLabel?: string;
  periodStart?: string;
  periodEnd?: string;
  currency?: string;
  timezone?: string;
  granularity?: string;
  updatedAt?: string;
  reportingDelaySeconds?: number;
  budgetMicroUsd?: number;
  chargedMicroUsd?: number;
  providerCostMicroUsd?: number | null;
  reservedMicroUsd?: number;
  remainingMicroUsd?: number;
  ledgerSpentMicroUsd?: number;
  ledgerReconciled?: boolean;
  totals?: {
    requests?: number;
    errors?: number;
    tokensIn?: number;
    tokensCached?: number;
    tokensOut?: number;
    tokensReasoning?: number;
    medianLatencyMs?: number | null;
    p95LatencyMs?: number | null;
  };
  byKey?: Array<{
    keyId: string;
    keyName?: string;
    keyPrefix?: string;
    revoked?: boolean;
    revokedAt?: string | null;
    requests?: number;
    errors?: number;
    tokensIn?: number;
    tokensCached?: number;
    tokensOut?: number;
    tokensReasoning?: number;
    chargedMicroUsd?: number;
    providerCostMicroUsd?: number | null;
  }>;
  byModel?: Array<{
    model: string;
    requests?: number;
    errors?: number;
    tokensIn?: number;
    tokensCached?: number;
    tokensOut?: number;
    tokensReasoning?: number;
    chargedMicroUsd?: number | null;
    unpricedRequests?: number;
    medianLatencyMs?: number | null;
    p95LatencyMs?: number | null;
  }>;
  series?: Array<{
    period?: string;
    day?: string;
    keyId: string;
    keyName?: string;
    keyPrefix?: string;
    keyRevokedAt?: string | null;
    model: string;
    requests?: number;
    errors?: number;
    tokensIn?: number;
    tokensCached?: number;
    tokensOut?: number;
    tokensReasoning?: number;
    chargedMicroUsd?: number | null;
    unpricedRequests?: number;
    medianLatencyMs?: number | null;
    p95LatencyMs?: number | null;
  }>;
};

type WireInferenceReserveAdmission = {
  admitted: boolean;
  httpStatus?: number;
  reason?: string;
  idempotentReplay?: boolean;
  reservation?: {
    requestId?: string;
    reservedMicroUsd?: number;
    latencyMs?: number | null;
  } | null;
  remainingAccountMicroUsd?: number | null;
};

type WireSocialAccountSummary = {
  accountId: string;
  handle?: string | null;
  displayName?: string | null;
  avatarUrl?: string | null;
  roxEmail?: string | null;
  externalLoginEmail?: string;
  externalSignInEmail?: string;
  email?: string;
};

type WireContactBookEntryView = {
  target: WireSocialAccountSummary;
  nickname?: string | null;
  privateNote?: string | null;
  tags?: string[];
  isFavorite?: boolean;
  isFriend?: boolean;
  createdAt?: string;
  updatedAt?: string;
};

type WireSocialSearchHit = {
  account: WireSocialAccountSummary;
  inContactBook?: boolean;
  nickname?: string | null;
  isFriend?: boolean;
};

type WireFriendshipRecord = {
  accountLow: string;
  accountHigh: string;
  initiatorAccountId: string;
  status: 'pending' | 'accepted' | 'declined' | 'canceled' | 'removed';
  createdAt?: string;
  updatedAt?: string;
};

type WireAccountBlockRecord = {
  blockerAccountId: string;
  blockedAccountId: string;
  reason?: string | null;
  createdAt?: string;
};

type WireContactPayload =
  | WireContactBookEntryView
  | WireSocialSearchHit
  | (ContactItem & { externalSignInEmail?: string; email?: string });

function formatMicroUsdNumber(microUsd: number): string {
  if (!Number.isFinite(microUsd)) return '0.00';
  const usd = microUsd / 1_000_000;
  if (usd === 0) return '0.00';
  if (Math.abs(usd) < 0.01) return usd.toFixed(4);
  return usd.toFixed(2);
}

function formatMicroUsdCurrency(microUsd: number, currency = 'USD'): string {
  const formatted = formatMicroUsdNumber(microUsd);
  const code = currency.trim().toUpperCase() || 'USD';
  return code === 'USD' ? `$${formatted}` : `${formatted} ${code}`;
}

function formatKeyLimits(limits?: WireRoxKeyLimits | null): string {
  if (!limits) return '—';
  const parts: string[] = [];
  if (typeof limits.budgetMicroUsd === 'number') {
    parts.push(formatMicroUsdCurrency(limits.budgetMicroUsd));
  }
  if (typeof limits.rpm === 'number') {
    parts.push(`${limits.rpm} RPM`);
  }
  if (typeof limits.tpm === 'number') {
    parts.push(`${limits.tpm} TPM`);
  }
  if (typeof limits.maxConcurrency === 'number') {
    parts.push(`${limits.maxConcurrency} conc.`);
  }
  return parts.length > 0 ? parts.join(' · ') : '—';
}

function mapInferenceKeyStatus(
  status: string | undefined,
  claimable?: boolean
): InferenceKeyStatus {
  if (status === 'revoked' || status === 'expired') {
    return 'revoked';
  }
  if (status === 'rotated') {
    return 'rotated';
  }
  if (claimable === true || status === 'ready_to_claim') {
    return 'ready_to_claim';
  }
  return 'active';
}

function mapInferenceKeyMetadata(
  raw: WireInferenceKeyMetadata,
  fallbackName?: string
): InferenceKeyMetadata {
  const id = raw.id ?? raw.keyId ?? '';
  return {
    id,
    name: raw.name ?? fallbackName ?? raw.slot ?? id,
    prefix: raw.prefix ?? raw.keyPrefix ?? '',
    lastFour: raw.lastFour ?? raw.keyLast4 ?? '',
    status: mapInferenceKeyStatus(raw.status, raw.claimable),
    limitLabel:
      typeof raw.limitLabel === 'string'
        ? raw.limitLabel
        : formatKeyLimits(raw.limits),
    lastUsedAt: raw.lastUsedAt ?? null,
    createdAt: raw.createdAt ?? '',
  };
}

function mapKeyOperationResponse(
  payload:
    | { apiBaseUrl?: string; operation: WireRoxKeyOperationStatus }
    | { key: WireInferenceKeyMetadata }
    | WireInferenceKeyMetadata,
  fallbackName?: string
): InferenceKeyMetadata {
  if ('operation' in payload && payload.operation) {
    const op = payload.operation;
    const id = op.keyId ?? op.operationId;
    const status: InferenceKeyStatus =
      op.state === 'revoked' || op.state === 'revoking'
        ? 'revoked'
        : op.claimedAt
          ? 'active'
          : 'ready_to_claim';
    return {
      id,
      name: fallbackName ?? op.slot ?? id,
      prefix: op.keyPrefix ?? '',
      lastFour: op.keyLast4 ?? '',
      status,
      limitLabel: '—',
      lastUsedAt: null,
      createdAt: op.claimedAt ?? new Date().toISOString(),
    };
  }
  if ('key' in payload && payload.key) {
    return mapInferenceKeyMetadata(payload.key, fallbackName);
  }
  return mapInferenceKeyMetadata(
    payload as WireInferenceKeyMetadata,
    fallbackName
  );
}

function isInferenceUsageState(
  payload: unknown
): payload is InferenceUsageState {
  return (
    typeof payload === 'object' &&
    payload !== null &&
    'kind' in payload &&
    typeof (payload as { kind?: unknown }).kind === 'string'
  );
}

function mapInferenceUsageReport(
  payload: InferenceUsageState | WireAccountInferenceUsageReport
): InferenceUsageState {
  if (isInferenceUsageState(payload)) {
    return payload;
  }

  if (!payload.paidAccessConfigured) {
    return { kind: 'disabled' };
  }

  const currency = payload.currency?.trim() || 'USD';
  const timezone = payload.timezone?.trim() || 'UTC';
  const updatedAt = payload.updatedAt ?? '';
  const remainingMicroUsd = payload.remainingMicroUsd ?? 0;
  const chargedMicroUsd = payload.chargedMicroUsd ?? 0;
  const totals = payload.totals;
  const requests = totals?.requests ?? 0;

  const keys = (payload.byKey ?? []).map((item) => ({
    id: item.keyId,
    label: item.keyName || item.keyPrefix || item.keyId,
    ...(item.revoked || item.revokedAt ? { revoked: true } : {}),
  }));

  const models = (payload.byModel ?? []).map((item) => item.model);
  const series = payload.series ?? [];

  if (
    remainingMicroUsd === 0 &&
    chargedMicroUsd === 0 &&
    requests === 0 &&
    series.length === 0
  ) {
    return {
      kind: 'zero',
      currency,
      timezone,
      updatedAt,
      balanceFormatted: formatMicroUsdCurrency(0, currency),
      keys,
      models,
    };
  }

  return {
    kind: 'ready',
    currency,
    timezone,
    updatedAt,
    balanceFormatted: formatMicroUsdCurrency(remainingMicroUsd, currency),
    totalCostFormatted: formatMicroUsdCurrency(chargedMicroUsd, currency),
    inputTokens: totals?.tokensIn ?? 0,
    cachedTokens: totals?.tokensCached ?? 0,
    outputTokens: totals?.tokensOut ?? 0,
    errorCount: totals?.errors ?? 0,
    medianLatencyMs: totals?.medianLatencyMs ?? null,
    p95LatencyMs: totals?.p95LatencyMs ?? null,
    keys,
    models,
    rows: series.map((point) => ({
      date: point.day || point.period || '',
      keyId: point.keyId,
      keyLabel: point.keyName || point.keyPrefix || point.keyId,
      model: point.model,
      inputTokens: point.tokensIn ?? 0,
      cachedTokens: point.tokensCached ?? 0,
      outputTokens: point.tokensOut ?? 0,
      cost:
        point.chargedMicroUsd == null
          ? '—'
          : formatMicroUsdNumber(point.chargedMicroUsd),
      errors: point.errors ?? 0,
      medianLatencyMs: point.medianLatencyMs ?? null,
      p95LatencyMs: point.p95LatencyMs ?? null,
    })),
  };
}

function isConnectionTestResult(
  payload: unknown
): payload is InferenceConnectionTestResult {
  return (
    typeof payload === 'object' &&
    payload !== null &&
    'kind' in payload &&
    typeof (payload as { kind?: unknown }).kind === 'string'
  );
}

function mapAdmissionCheckResponse(
  payload: InferenceConnectionTestResult | WireInferenceReserveAdmission,
  elapsedMs: number
): InferenceConnectionTestResult {
  if (isConnectionTestResult(payload)) {
    return payload;
  }

  if (payload.admitted) {
    const reservedMicroUsd = payload.reservation?.reservedMicroUsd ?? 0;
    const latencyMs =
      typeof payload.reservation?.latencyMs === 'number'
        ? payload.reservation.latencyMs
        : Math.max(0, elapsedMs);
    return {
      kind: 'ok',
      estimatedCost: formatMicroUsdCurrency(reservedMicroUsd, 'USD'),
      latencyMs,
    };
  }

  const reason = payload.reason?.trim() ?? '';
  if (reason === 'paid_access_not_configured' || reason === 'paid_disabled') {
    return { kind: 'paid_access_not_configured' };
  }

  return {
    kind: 'error',
    message: reason || 'Inference admission check failed',
    referenceCode: makeRefCode('ADM'),
  };
}

function mapWireContact(raw: WireContactPayload): ContactItem {
  if ('target' in raw && raw.target) {
    const target = raw.target;
    return projectSafeContact({
      id: target.accountId,
      handle: target.handle ?? '',
      displayName:
        target.displayName ?? raw.nickname ?? target.handle ?? target.accountId,
      roxEmail: target.roxEmail ?? undefined,
      showRoxEmail: Boolean(target.roxEmail),
      relationship: raw.isFriend ? 'friend' : 'none',
      favorite: Boolean(raw.isFavorite),
      personalNote: raw.privateNote ?? '',
      personalTags: Array.isArray(raw.tags) ? raw.tags : [],
    });
  }

  if ('account' in raw && raw.account) {
    const account = raw.account;
    return projectSafeContact({
      id: account.accountId,
      handle: account.handle ?? '',
      displayName:
        account.displayName ??
        raw.nickname ??
        account.handle ??
        account.accountId,
      roxEmail: account.roxEmail ?? undefined,
      showRoxEmail: Boolean(account.roxEmail),
      relationship: raw.isFriend ? 'friend' : 'none',
      favorite: false,
      personalNote: '',
      personalTags: [],
    });
  }

  return projectSafeContact(
    raw as ContactItem & { externalSignInEmail?: string; email?: string }
  );
}

function mapRelationshipFromWire(
  action:
    | 'add_friend'
    | 'accept_friend'
    | 'remove_friend'
    | 'block'
    | 'unblock',
  raw: WireFriendshipRecord | WireAccountBlockRecord | undefined,
  viewerAccountId: string
): ContactRelationship {
  if (raw && 'status' in raw) {
    if (raw.status === 'accepted') return 'friend';
    if (raw.status === 'pending') {
      return raw.initiatorAccountId === viewerAccountId ||
        action === 'add_friend'
        ? 'outgoing_request'
        : 'incoming_request';
    }
    return 'none';
  }

  switch (action) {
    case 'add_friend':
      return 'outgoing_request';
    case 'accept_friend':
      return 'friend';
    case 'remove_friend':
    case 'unblock':
      return 'none';
    case 'block':
      return 'blocked';
  }
}

/**
 * Default live HTTP client wired to Rox backend services.
 */
export function createHttpRoxAccountClient(): RoxAccountClient {
  // Per-account safe contact metadata cache so relationship endpoints that
  // return only FriendshipRecord / AccountBlockRecord / 204 keep contact card labels intact.
  const contactCache = new Map<string, ContactItem>();

  return {
    fetchOverview: (ctx) =>
      fetchJson<OverviewSnapshot>(authUrl('/account/overview'), {
        method: 'GET',
        signal: ctx.signal,
      }),
    fetchAccountQuotas: async (ctx) => {
      try {
        return await fetchJson<AccountQuotasSnapshot>(
          authUrl('/account/quotas'),
          {
            method: 'GET',
            signal: ctx.signal,
          }
        );
      } catch (err) {
        if (ctx.signal.aborted) throw err;
        return {
          aiPaused: false,
          freeFallbackEnabled: false,
          freeFallbackModels: [],
          anyFallbackActive: false,
          pools: [],
        };
      }
    },
    retryProvisioning: (ctx) =>
      fetchJson<OverviewSnapshot>(authUrl('/account/provisioning/retry'), {
        method: 'POST',
        signal: ctx.signal,
      }),
    fetchProfilePrivacy: (ctx) =>
      fetchJson<ProfilePrivacySnapshot>(authUrl('/account/profile'), {
        method: 'GET',
        signal: ctx.signal,
      }),
    updateProfilePrivacy: (ctx, patch) =>
      fetchJson<ProfilePrivacySnapshot>(authUrl('/account/profile'), {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(patch),
        signal: ctx.signal,
      }),
    fetchSecurityDevices: (ctx) =>
      fetchJson<SecurityDevicesSnapshot>(authUrl('/account/security'), {
        method: 'GET',
        signal: ctx.signal,
      }),
    addPasskey: (ctx, name) =>
      fetchJson<PasskeyItem>(authUrl('/account/passkeys'), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name }),
        signal: ctx.signal,
      }),
    renamePasskey: (ctx, passkeyId, name) =>
      fetchJson<void>(
        authUrl(`/account/passkeys/${encodeURIComponent(passkeyId)}`),
        {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ name }),
          signal: ctx.signal,
        }
      ),
    revokePasskey: (ctx, passkeyId) =>
      fetchJson<void>(
        authUrl(`/account/passkeys/${encodeURIComponent(passkeyId)}`),
        {
          method: 'DELETE',
          signal: ctx.signal,
        }
      ),
    revokeSession: (ctx, sessionId) =>
      fetchJson<void>(
        authUrl(`/account/sessions/${encodeURIComponent(sessionId)}`),
        {
          method: 'DELETE',
          signal: ctx.signal,
        }
      ),
    revokeOtherSessions: (ctx) =>
      fetchJson<void>(authUrl('/account/sessions/others'), {
        method: 'DELETE',
        signal: ctx.signal,
      }),
    fetchRoxMail: (ctx) =>
      fetchJson<RoxMailSnapshot>(authUrl('/account/mail'), {
        method: 'GET',
        signal: ctx.signal,
      }),
    setPrimarySender: (ctx, address) =>
      fetchJson<RoxMailSnapshot>(authUrl('/account/mail/primary-sender'), {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ address }),
        signal: ctx.signal,
      }),
    retryRoxMail: (ctx) =>
      fetchJson<RoxMailSnapshot>(authUrl('/account/mail/retry'), {
        method: 'POST',
        signal: ctx.signal,
      }),
    fetchStorage: (ctx) =>
      fetchJson<StoragePersonalSnapshot>(authUrl('/account/storage'), {
        method: 'GET',
        signal: ctx.signal,
      }),
    updateStorageContribution: (ctx, consentedCapBytes) =>
      fetchJson<StoragePersonalSnapshot>(
        authUrl('/account/storage/contribution'),
        {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            consented_cap_bytes: consentedCapBytes,
            team_id: ctx.teamId,
          }),
          signal: ctx.signal,
        }
      ),
    emptyTrash: (ctx) =>
      fetchJson<StoragePersonalSnapshot>(authUrl('/account/storage/trash'), {
        method: 'DELETE',
        signal: ctx.signal,
      }),
    fetchInferenceKeys: async (ctx) => {
      const payload = await fetchJson<{
        apiBaseUrl?: string;
        keys?: WireInferenceKeyMetadata[];
      }>(authUrl('/account/inference/keys'), {
        method: 'GET',
        signal: ctx.signal,
      });
      return (payload.keys ?? []).map((item) => mapInferenceKeyMetadata(item));
    },
    createInferenceKey: async (ctx, name) => {
      const payload = await fetchJson<
        | { apiBaseUrl?: string; operation: WireRoxKeyOperationStatus }
        | { key: WireInferenceKeyMetadata }
        | WireInferenceKeyMetadata
      >(authUrl('/account/inference/keys'), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name }),
        signal: ctx.signal,
      });
      return mapKeyOperationResponse(payload, name);
    },
    claimInferenceKey: async (ctx, keyId) => {
      const payload = await fetchJson<{
        apiBaseUrl?: string;
        plaintextKeyOnce?: string;
        secret?: string;
        key: WireInferenceKeyMetadata;
      }>(
        authUrl(`/account/inference/keys/${encodeURIComponent(keyId)}/claim`),
        {
          method: 'POST',
          headers: { 'Cache-Control': 'no-store' },
          signal: ctx.signal,
        }
      );
      const secret = payload.plaintextKeyOnce ?? payload.secret;
      if (typeof secret !== 'string' || secret.length === 0) {
        throw new Error('Claim response did not include a one-time key secret');
      }
      return { secret, key: mapInferenceKeyMetadata(payload.key) };
    },
    rotateInferenceKey: async (ctx, keyId) => {
      const payload = await fetchJson<
        | { apiBaseUrl?: string; operation: WireRoxKeyOperationStatus }
        | { key: WireInferenceKeyMetadata }
        | WireInferenceKeyMetadata
      >(
        authUrl(`/account/inference/keys/${encodeURIComponent(keyId)}/rotate`),
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({}),
          signal: ctx.signal,
        }
      );
      return mapKeyOperationResponse(payload);
    },
    revokeInferenceKey: async (ctx, keyId) => {
      await fetchJson<unknown>(
        authUrl(`/account/inference/keys/${encodeURIComponent(keyId)}`),
        {
          method: 'DELETE',
          signal: ctx.signal,
        }
      );
    },
    testInferenceConnection: async (ctx, keyId) => {
      const startedAt = Date.now();
      try {
        const payload = await fetchJson<
          InferenceConnectionTestResult | WireInferenceReserveAdmission
        >(authUrl('/account/inference/admission-check'), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            requestId: makeRefCode('TEST'),
            externalKeyId: keyId,
            model: 'auto',
            route: '/v1/chat/completions',
            estimatedInputTokens: 32,
            maxOutputTokens: 16,
          }),
          signal: ctx.signal,
        });
        return mapAdmissionCheckResponse(payload, Date.now() - startedAt);
      } catch (err) {
        if (ctx.signal.aborted) {
          throw err;
        }
        const typed = err as FetchJsonError;
        if (
          typed.code === 'paid_access_not_configured' ||
          typed.code === 'paid_disabled'
        ) {
          return { kind: 'paid_access_not_configured' };
        }
        return {
          kind: 'error',
          message: typed.message || 'Inference admission check failed',
          referenceCode: typed.referenceCode ?? makeRefCode('ADM'),
        };
      }
    },
    fetchInferenceUsage: async (ctx, params) => {
      const search = new URLSearchParams();
      const now = new Date();
      const days = params.period === '7d' ? 7 : 30;
      const from = new Date(now.getTime() - days * 24 * 60 * 60 * 1000);
      search.set('from', from.toISOString());
      search.set('to', now.toISOString());
      search.set('granularity', 'day');
      if (params.keyId) search.set('keyId', params.keyId);
      if (params.model) search.set('model', params.model);
      try {
        const payload = await fetchJson<
          InferenceUsageState | WireAccountInferenceUsageReport
        >(authUrl(`/account/inference/usage?${search.toString()}`), {
          method: 'GET',
          signal: ctx.signal,
        });
        return mapInferenceUsageReport(payload);
      } catch (err) {
        if (ctx.signal.aborted) {
          throw err;
        }
        const typed = err as FetchJsonError;
        if (typed.status === 503 || typed.status === 502) {
          return {
            kind: 'unavailable',
            referenceCode: typed.referenceCode ?? makeRefCode('USG'),
          };
        }
        if (typed.status === 404 || typed.status === 403) {
          return { kind: 'disabled' };
        }
        return {
          kind: 'error',
          referenceCode: typed.referenceCode ?? makeRefCode('USG'),
          message: typed.message || 'Failed to load inference usage',
        };
      }
    },
    fetchTeamWorkspace: async (ctx) => {
      if (!ctx.teamId) return null;
      const raw = await fetchJson<
        (TeamWorkspaceSnapshot & Record<string, unknown>) | null
      >(authUrl(`/account/teams/${encodeURIComponent(ctx.teamId)}/workspace`), {
        method: 'GET',
        signal: ctx.signal,
      });
      return raw ? projectSafeTeamWorkspace(raw) : null;
    },
    createTeam: async (ctx, input) => {
      const raw = await fetchJson<
        TeamWorkspaceSnapshot & Record<string, unknown>
      >(authUrl('/account/teams'), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(input),
        signal: ctx.signal,
      });
      return projectSafeTeamWorkspace(raw);
    },
    joinTeam: async (ctx, inviteInput) => {
      const raw = await fetchJson<
        TeamWorkspaceSnapshot & Record<string, unknown>
      >(authUrl('/account/teams/join'), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ invite: inviteInput }),
        signal: ctx.signal,
      });
      return projectSafeTeamWorkspace(raw);
    },
    reviewJoinApplication: async (ctx, applicationId, decision) => {
      const raw = await fetchJson<
        TeamWorkspaceSnapshot & Record<string, unknown>
      >(
        authUrl(
          `/account/teams/${encodeURIComponent(ctx.teamId ?? '')}/applications/${encodeURIComponent(applicationId)}`
        ),
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ decision }),
          signal: ctx.signal,
        }
      );
      return projectSafeTeamWorkspace(raw);
    },
    fetchContacts: async (ctx, query) => {
      const trimmed = query.trim();
      const path = trimmed
        ? `/social/search?q=${encodeURIComponent(trimmed)}`
        : '/social/contacts';
      const payload = await fetchJson<
        WireContactPayload[] | { contacts?: WireContactPayload[] }
      >(contactsUrl(path), {
        method: 'GET',
        signal: ctx.signal,
      });
      const items = Array.isArray(payload) ? payload : (payload.contacts ?? []);
      const mapped = items.map(mapWireContact);
      for (const item of mapped) {
        contactCache.set(`${ctx.accountId}:${item.id}`, item);
      }
      return mapped;
    },
    updateContactPersonalData: async (ctx, contactId, patch) => {
      const cacheKey = `${ctx.accountId}:${contactId}`;
      const cached = contactCache.get(cacheKey);
      const raw = await fetchJson<WireContactPayload>(
        contactsUrl(`/social/contacts/${encodeURIComponent(contactId)}`),
        {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            privateNote:
              patch.personalNote !== undefined
                ? patch.personalNote
                : cached?.personalNote || null,
            tags: patch.personalTags ?? cached?.personalTags ?? [],
            isFavorite: patch.favorite ?? cached?.favorite ?? false,
          }),
          signal: ctx.signal,
        }
      );
      const mapped = mapWireContact(raw);
      contactCache.set(cacheKey, mapped);
      return mapped;
    },
    updateContactRelationship: async (ctx, contactId, action) => {
      const encodedId = encodeURIComponent(contactId);
      let url: string;
      let method: 'POST' | 'DELETE';
      switch (action) {
        case 'add_friend':
          url = contactsUrl(`/social/friends/requests/${encodedId}`);
          method = 'POST';
          break;
        case 'accept_friend':
          url = contactsUrl(`/social/friends/requests/${encodedId}/accept`);
          method = 'POST';
          break;
        case 'remove_friend':
          url = contactsUrl(`/social/friends/${encodedId}`);
          method = 'DELETE';
          break;
        case 'block':
          url = contactsUrl(`/social/blocked/${encodedId}`);
          method = 'POST';
          break;
        case 'unblock':
          url = contactsUrl(`/social/blocked/${encodedId}`);
          method = 'DELETE';
          break;
      }

      const raw = await fetchJson<
        | WireFriendshipRecord
        | WireAccountBlockRecord
        | WireContactPayload
        | undefined
      >(url, {
        method,
        signal: ctx.signal,
      });

      const cacheKey = `${ctx.accountId}:${contactId}`;
      if (
        raw &&
        (('target' in raw && raw.target) ||
          ('account' in raw && raw.account) ||
          ('handle' in raw && 'relationship' in raw))
      ) {
        const mapped = mapWireContact(raw as WireContactPayload);
        contactCache.set(cacheKey, mapped);
        return mapped;
      }

      const relationship = mapRelationshipFromWire(
        action,
        raw as WireFriendshipRecord | WireAccountBlockRecord | undefined,
        ctx.accountId
      );
      const cached = contactCache.get(cacheKey);
      const next = projectSafeContact({
        ...(cached ?? {
          id: contactId,
          handle: '',
          displayName: '',
          showRoxEmail: false,
          relationship,
          favorite: false,
          personalNote: '',
          personalTags: [],
        }),
        id: contactId,
        relationship,
      });
      contactCache.set(cacheKey, next);
      return next;
    },
    reportContact: async (ctx, contactId, reason) => {
      const trimmed = reason.trim();
      const lower = trimmed.toLowerCase();
      const isCategorySlug = /^[a-z0-9_-]{1,64}$/.test(lower);
      await fetchJson<unknown>(contactsUrl('/social/reports'), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          targetKind: 'account',
          targetId: contactId,
          category: isCategorySlug ? lower : 'user_report',
          summary: isCategorySlug ? null : trimmed.slice(0, 1000) || null,
        }),
        signal: ctx.signal,
      });
    },
  };
}
