import { SERVER_HOSTS } from '@core/constant/servers';
import { platformFetch } from '@core/util/platformFetch';
import type {
  AccountScopeKind,
  ContactItem,
  DmPolicy,
  InferenceConnectionTestResult,
  InferenceKeyMetadata,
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
    try {
      const err = (await response.json()) as {
        code?: string;
        message?: string;
        referenceCode?: string;
      };
      if (err.referenceCode) refCode = err.referenceCode;
      if (err.message) message = err.message;
    } catch {
      // keep fallback error details
    }
    const error = new Error(message) as Error & {
      status?: number;
      referenceCode?: string;
    };
    error.status = response.status;
    error.referenceCode = refCode;
    throw error;
  }
  if (response.status === 204) {
    return undefined as T;
  }
  return (await response.json()) as T;
}

/**
 * Default live HTTP client wired to Rox backend services.
 */
export function createHttpRoxAccountClient(): RoxAccountClient {
  return {
    fetchOverview: (ctx) =>
      fetchJson<OverviewSnapshot>(authUrl('/account/overview'), {
        method: 'GET',
        signal: ctx.signal,
      }),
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
      const payload = await fetchJson<{ keys?: InferenceKeyMetadata[] }>(
        authUrl('/account/inference/keys'),
        {
          method: 'GET',
          signal: ctx.signal,
        }
      );
      return payload.keys ?? [];
    },
    createInferenceKey: (ctx, name) =>
      fetchJson<InferenceKeyMetadata>(authUrl('/account/inference/keys'), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name }),
        signal: ctx.signal,
      }),
    claimInferenceKey: async (ctx, keyId) => {
      const payload = await fetchJson<{
        apiBaseUrl?: string;
        plaintextKeyOnce?: string;
        secret?: string;
        key: InferenceKeyMetadata;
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
      return { secret, key: payload.key };
    },
    rotateInferenceKey: (ctx, keyId) =>
      fetchJson<InferenceKeyMetadata>(
        authUrl(`/account/inference/keys/${encodeURIComponent(keyId)}/rotate`),
        {
          method: 'POST',
          signal: ctx.signal,
        }
      ),
    revokeInferenceKey: (ctx, keyId) =>
      fetchJson<void>(
        authUrl(`/account/inference/keys/${encodeURIComponent(keyId)}`),
        {
          method: 'DELETE',
          signal: ctx.signal,
        }
      ),
    testInferenceConnection: (ctx, keyId) =>
      fetchJson<InferenceConnectionTestResult>(
        authUrl('/account/inference/admission-check'),
        {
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
        }
      ),
    fetchInferenceUsage: async (ctx, params) => {
      const search = new URLSearchParams();
      if (params.keyId) search.set('keyId', params.keyId);
      if (params.model) search.set('model', params.model);
      search.set('granularity', params.period === '7d' ? 'day' : 'day');
      try {
        return await fetchJson<InferenceUsageState>(
          authUrl(`/account/inference/usage?${search.toString()}`),
          {
            method: 'GET',
            signal: ctx.signal,
          }
        );
      } catch (err) {
        const typed = err as Error & {
          status?: number;
          referenceCode?: string;
        };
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
      const qs = query.trim() ? `?q=${encodeURIComponent(query.trim())}` : '';
      const payload = await fetchJson<{
        contacts?: Array<ContactItem & { externalSignInEmail?: string }>;
      }>(contactsUrl(`/contacts${qs}`), {
        method: 'GET',
        signal: ctx.signal,
      });
      return (payload.contacts ?? []).map(projectSafeContact);
    },
    updateContactPersonalData: async (ctx, contactId, patch) => {
      const raw = await fetchJson<
        ContactItem & { externalSignInEmail?: string }
      >(contactsUrl(`/contacts/${encodeURIComponent(contactId)}/personal`), {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(patch),
        signal: ctx.signal,
      });
      return projectSafeContact(raw);
    },
    updateContactRelationship: async (ctx, contactId, action) => {
      const raw = await fetchJson<
        ContactItem & { externalSignInEmail?: string }
      >(
        contactsUrl(`/contacts/${encodeURIComponent(contactId)}/relationship`),
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ action }),
          signal: ctx.signal,
        }
      );
      return projectSafeContact(raw);
    },
    reportContact: (ctx, contactId, reason) =>
      fetchJson<void>(
        contactsUrl(`/contacts/${encodeURIComponent(contactId)}/report`),
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ reason }),
          signal: ctx.signal,
        }
      ),
  };
}
