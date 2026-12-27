import { SERVER_HOSTS } from '@core/constant/servers';
import { platformFetch } from '@core/util/platformFetch';

/**
 * HTTP client for the platform owner boundary.
 *
 * Server endpoints (services/authentication_service/src/api/owner.rs):
 * - GET  /owner/session            -> { owner_account_id, csrf_token }
 * - POST /owner/read               -> { domain, query } -> domain projection
 * - GET  /owner/audit?...         -> { events, next_before }
 * - POST /owner/commands/preview  -> { preview_id, command, version,
 *                                      challenge, rp_id, user_verification,
 *                                      allow_credentials, expires_at,
 *                                      before, after, next_before }
 * - POST /owner/commands/execute   -> { command_id, target_id, generation,
 *                                      result? } (replay-safe receipt)
 * - GET  /owner/exports/{id}       -> audit export payload
 *
 * Read/preview/execute require the `x-rox-owner-csrf` header issued with the
 * session. No personal data ever goes into the URL: every selector travels in
 * the POST body as an opaque id.
 */

export const OWNER_CSRF_HEADER = 'x-rox-owner-csrf';

export type OwnerDomain =
  | 'directory'
  | 'membership'
  | 'policy'
  | 'services'
  | 'capacity'
  | 'supply'
  | 'allocations'
  | 'team_limits'
  | 'admins';

export type TeamLimitSpec = {
  max_members?: number | null;
  ai_budget_usd_month?: number | null;
  ai_ru_limit_window?: number | null;
  storage_quota_gb?: number | null;
  max_active_routines?: number | null;
  max_custom_agents?: number | null;
  max_mailboxes?: number | null;
  max_api_keys?: number | null;
  enabled_apps: string[];
  fallback_to_free_pool: boolean;
};

export type TeamLimitRow = {
  team_id: string;
  name: string;
  slug?: string | null;
  member_count: number;
  limits: TeamLimitSpec;
  /** Its members' daily limit for their bots; null when none is set. */
  bot_daily_limit_micros?: number | null;
  updated_at?: string | null;
};

export type TeamLimitsResponse = {
  teams: TeamLimitRow[];
  available_apps: string[];
  /** The bots' daily limit where neither a team nor a person has their own,
   *  and that of the person asked for. In micro-dollars. */
  bot_daily_limit?: {
    default_micros: number;
    platform_micros: number | null;
    user: { user_id: string; limit_micros: number | null } | null;
  };
  generated_at?: string;
};

/** Whom a size of the bots' daily limit is for. */
export type BotDailyLimitTarget =
  | { scope: 'platform' }
  | { scope: 'team'; team_id: string }
  | { scope: 'user'; user_id: string };

export type PlatformAdminRow = {
  admin_id: string;
  email: string;
  account_id?: string | null;
  role: 'owner' | 'admin';
  note: string;
  granted_at: string;
  revoked_at?: string | null;
  active: boolean;
};

export type PlatformAdminsResponse = {
  admins: PlatformAdminRow[];
  active_owner_count: number;
  bootstrap_email: string;
  generated_at?: string;
};

export type PoolCapacitySummary = {
  raw_cap: number;
  effective_cap: number;
  used: number;
  remaining: number;
  allocated: number;
  overcommit_pct: number;
  overcommit_state: 'guaranteed' | 'pooled_ok' | 'over_target';
};

export type UpstreamSourceRow = {
  source_id: string;
  pool_id: string;
  provider: string;
  route_provider?: string | null;
  telemetry_live?: boolean;
  zero_provider_tariff?: boolean;
  max_request_micro_usd?: number | null;
  /** Stored rolling 24h spend ceiling in USD (USD pools only); absent on older servers. */
  daily_cap_usd?: number | null;
  /** Stored rolling 30d spend ceiling in USD (USD pools only); absent on older servers. */
  monthly_cap_usd?: number | null;
  /** 24h ceiling the gateway currently enforces, from live telemetry. */
  live_daily_cap_usd?: number | null;
  /** 30d ceiling the gateway currently enforces, from live telemetry. */
  live_monthly_cap_usd?: number | null;
  source_kind: 'api_key' | 'subscription' | 'free_upstream';
  display_name: string;
  secret_hint: string;
  models: string[];
  hard_cap_amount: number;
  observed_cap_amount?: number | null;
  live_hard_cap_amount?: number | null;
  used_in_window?: number;
  hard_cap_rpm?: number | null;
  max_concurrency: number;
  priority: number;
  status:
    | 'healthy'
    | 'degraded'
    | 'cooldown'
    | 'exhausted'
    | 'auth_expired'
    | 'paused';
  cooldown_until?: string | null;
  last_429_at?: string | null;
  window_reset_at?: string | null;
};

export type SupplyPoolRow = {
  pool_id: string;
  name: string;
  pool_role: 'primary' | 'fallback_free';
  pool_kind: 'subscription' | 'api_key' | 'free_upstream';
  unit: 'ru' | 'usd' | 'rpm';
  window_kind: '5h' | '24h' | '7d' | '30d' | 'unlimited';
  routing_strategy: string;
  target_overcommit_pct: number;
  safe_buffer_pct: number;
  fallback_pool_id?: string | null;
  fallback_on_user_quota: boolean;
  fallback_on_pool_exhausted: boolean;
  fallback_on_429: boolean;
  soft_rpm_per_user?: number | null;
  enabled: boolean;
  telemetry_live?: boolean;
  healthy_sources?: number;
  assigned_accounts?: number;
  fallback_requests_24h?: number;
  capacity?: PoolCapacitySummary;
  sources: UpstreamSourceRow[];
};

export type SupplyDashboard = {
  pools: SupplyPoolRow[];
  total_fallback_requests_24h?: number;
  telemetry_state?: 'live' | 'unavailable' | 'not_configured';
  free_fallback_pool_id: string;
  generated_at?: string;
};

export type AccountPoolAllocationItem = {
  pool_id: string;
  /** Stored mode; `inherit_preset` also when the account has no row. */
  mode: 'inherit_preset' | 'pooled_cap' | 'percent_of_pool' | 'blocked';
  has_override_row?: boolean;
  /** Stored personal limit, the amount the pool total counts. */
  limit_amount: number;
  /** What the gateway projection receives for this account and pool. */
  effective_mode?: 'pooled_cap' | 'percent_of_pool' | 'blocked';
  effective_source?: 'override' | 'preset' | 'none';
  effective_limit?: number | null;
  share_pct?: number | null;
  active_boost: number;
  total_limit?: number | null;
  allow_free_fallback?: boolean;
  ai_paused: boolean;
  /** Present only when the response says `usage_state: 'live'`. */
  used_in_window?: number;
  remaining?: number;
  fallback_requests_24h?: number;
  window_reset_at?: string | null;
};

export type AccountAllocationRow = {
  account_id: string;
  status: string;
  handle?: string | null;
  plan_tier?: string | null;
  allocations: AccountPoolAllocationItem[];
};

export type AllocationsMatrixResponse = {
  pools: Array<{
    pool_id: string;
    name: string;
    pool_kind: string;
    unit: 'ru' | 'usd' | 'rpm';
    window_kind: string;
    target_overcommit_pct: number;
    safe_buffer_pct: number;
    fallback_pool_id?: string | null;
    enabled: boolean;
    /** Configured capacity only; pool usage is not part of the matrix. */
    capacity: Omit<PoolCapacitySummary, 'used' | 'remaining'>;
  }>;
  accounts: AccountAllocationRow[];
  /** Absent or `unavailable`: no usage amount in the response is trusted. */
  usage_state?: 'live' | 'unavailable';
  page_limit?: number;
  /** Cursor of the next page: pass it back as `after`. */
  next_after?: string | null;
  presets: Array<{
    tier: string;
    pool_id: string;
    limit_amount: number;
    allow_free_fallback: boolean;
  }>;
  generated_at?: string;
};

export type OwnerReason =
  | 'security_review'
  | 'incident_response'
  | 'access_review'
  | 'privacy_request'
  | 'entitlement_change'
  | 'account_management'
  | 'policy_change';

export type OwnerAction =
  | { kind: 'issue_audit_export'; filter: OwnerAuditFilter }
  | { kind: 'revoke_export'; export_id: string }
  | { kind: 'revoke_owner'; account_id: string }
  | { kind: 'change'; domain: OwnerDomain; input: Record<string, unknown> };

export type OwnerCommand = {
  command_id: string;
  reason: OwnerReason;
  action: OwnerAction;
};

export type OwnerAuditFilter = {
  from?: string;
  until?: string;
  action?: string;
  before_id?: number;
  limit?: number;
};

export type OwnerAuditEvent = {
  event_id: number;
  request_id: string;
  occurred_at: string;
  phase: string;
  operation: string;
  action: string;
  command_id?: string | null;
  scope?: unknown;
  reason?: string | null;
  outcome: string;
  replay_of?: string | null;
  actor_account_id?: string;
  target_id?: string;
  before?: unknown;
  after?: unknown;
};

export type OwnerPreview = {
  preview_id: string;
  command: OwnerCommand;
  version: number;
  challenge: string;
  rp_id: string;
  user_verification: string;
  allow_credentials: string[];
  expires_at: string;
  before: unknown;
  after: unknown;
  next_before?: number | null;
  requires_assertion?: boolean;
};

export type OwnerSudoPreview = Pick<
  OwnerPreview,
  | 'preview_id'
  | 'challenge'
  | 'rp_id'
  | 'user_verification'
  | 'allow_credentials'
  | 'expires_at'
>;

export type OwnerAssertion = {
  credential_id: string;
  client_data_json: string;
  authenticator_data: string;
  signature: string;
};

export type OwnerReceipt = {
  command_id: string;
  target_id: string;
  generation: number;
  result?: unknown;
};

export type OwnerSession = {
  owner_account_id: string;
  csrf_token: string;
  sudo_expires_at?: string | null;
};

export type OwnerApiError = Error & {
  status: number;
  code: string;
  referenceCode: string;
  retryable: boolean;
};

function ownerUrl(path: string): string {
  return `${SERVER_HOSTS['auth-service']}${path}`;
}

function makeRefCode(prefix = 'OWN'): string {
  return `${prefix}-${Date.now().toString(36).toUpperCase()}`;
}

function toOwnerError(
  status: number,
  body: unknown,
  fallback: string
): OwnerApiError {
  let code = 'unknown';
  let message = fallback;
  if (body && typeof body === 'object') {
    const wire = body as { code?: unknown; error?: unknown; message?: unknown };
    if (typeof wire.code === 'string') code = wire.code;
    else if (typeof wire.error === 'string') code = wire.error;
    if (typeof wire.message === 'string' && wire.message.length > 0) {
      message = wire.message;
    }
  }
  const error = new Error(message) as OwnerApiError;
  error.status = status;
  error.code = code;
  error.referenceCode = makeRefCode();
  // 409 (stale version / duplicate) and 5xx / network failures are safe to
  // retry with the SAME command_id: execute is idempotent per command_id.
  // 4xx (except 409) means the request itself is wrong: do not resend blindly.
  error.retryable =
    status === 409 || status === 429 || status >= 500 || status === 0;
  return error;
}

async function requestJson<T>(
  path: string,
  init: { method: string; body?: unknown; csrf?: string; signal: AbortSignal }
): Promise<T> {
  let response: Response;
  try {
    response = await platformFetch(ownerUrl(path), {
      method: init.method,
      headers: {
        'content-type': 'application/json',
        ...(init.csrf ? { [OWNER_CSRF_HEADER]: init.csrf } : {}),
      },
      body: init.body === undefined ? undefined : JSON.stringify(init.body),
      cache: 'no-store',
      signal: init.signal,
    });
  } catch (networkError) {
    if ((networkError as Error)?.name === 'AbortError') throw networkError;
    // Lost gateway: status 0, retryable, never a success.
    throw toOwnerError(0, null, 'Шлюз недоступен: соединение потеряно');
  }
  if (!response.ok) {
    let body: unknown = null;
    try {
      body = await response.json();
    } catch {
      body = null;
    }
    throw toOwnerError(
      response.status,
      body,
      `Запрос отклонён (${response.status})`
    );
  }
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

function auditQuery(filter: OwnerAuditFilter): string {
  const params = new URLSearchParams();
  if (filter.from) params.set('from', filter.from);
  if (filter.until) params.set('until', filter.until);
  if (filter.action) params.set('action', filter.action);
  if (filter.before_id !== undefined)
    params.set('before_id', String(filter.before_id));
  if (filter.limit !== undefined) params.set('limit', String(filter.limit));
  const query = params.toString();
  return query ? `/owner/audit?${query}` : '/owner/audit';
}

export type OwnerRequestContext = {
  signal: AbortSignal;
};

export type OwnerAdminClient = {
  fetchSession: (ctx: OwnerRequestContext) => Promise<OwnerSession>;
  readDomain: (
    ctx: OwnerRequestContext,
    csrf: string,
    domain: OwnerDomain,
    query: Record<string, unknown>
  ) => Promise<unknown>;
  fetchAudit: (
    ctx: OwnerRequestContext,
    filter: OwnerAuditFilter
  ) => Promise<{ events: OwnerAuditEvent[]; next_before: number | null }>;
  previewCommand: (
    ctx: OwnerRequestContext,
    csrf: string,
    command: OwnerCommand
  ) => Promise<OwnerPreview>;
  executeCommand: (
    ctx: OwnerRequestContext,
    csrf: string,
    input: {
      command: OwnerCommand;
      preview_id: string;
      version: number;
      assertion?: OwnerAssertion;
    }
  ) => Promise<OwnerReceipt>;
  previewSudo?: (
    ctx: OwnerRequestContext,
    csrf: string
  ) => Promise<OwnerSudoPreview>;
  activateSudo?: (
    ctx: OwnerRequestContext,
    csrf: string,
    input: { preview_id: string; assertion: OwnerAssertion }
  ) => Promise<{ expires_at: string }>;
  downloadExport: (
    ctx: OwnerRequestContext,
    exportId: string
  ) => Promise<unknown>;
};

export function createHttpOwnerAdminClient(): OwnerAdminClient {
  return {
    fetchSession: (ctx) =>
      requestJson<OwnerSession>('/owner/session', {
        method: 'GET',
        signal: ctx.signal,
      }),
    readDomain: (ctx, csrf, domain, query) =>
      requestJson<unknown>('/owner/read', {
        method: 'POST',
        body: { domain, query },
        csrf,
        signal: ctx.signal,
      }),
    fetchAudit: (ctx, filter) =>
      requestJson<{ events: OwnerAuditEvent[]; next_before: number | null }>(
        auditQuery(filter),
        { method: 'GET', signal: ctx.signal }
      ),
    previewCommand: (ctx, csrf, command) =>
      requestJson<OwnerPreview>('/owner/commands/preview', {
        method: 'POST',
        body: command,
        csrf,
        signal: ctx.signal,
      }),
    executeCommand: (ctx, csrf, input) =>
      requestJson<OwnerReceipt>('/owner/commands/execute', {
        method: 'POST',
        body: {
          command: input.command,
          preview_id: input.preview_id,
          version: input.version,
          assertion: input.assertion,
        },
        csrf,
        signal: ctx.signal,
      }),
    previewSudo: (ctx, csrf) =>
      requestJson<OwnerSudoPreview>('/owner/sudo/preview', {
        method: 'POST',
        body: {},
        csrf,
        signal: ctx.signal,
      }),
    activateSudo: (ctx, csrf, body) =>
      requestJson<{ expires_at: string }>('/owner/sudo/activate', {
        method: 'POST',
        body,
        csrf,
        signal: ctx.signal,
      }),
    downloadExport: (ctx, exportId) =>
      requestJson<unknown>(`/owner/exports/${exportId}`, {
        method: 'GET',
        signal: ctx.signal,
      }),
  };
}

/** Fresh command id per draft. Retries MUST reuse it: execute is idempotent. */
export function newCommandId(): string {
  const random = crypto?.randomUUID?.bind(crypto);
  if (random) return random();
  return `cmd-${Date.now().toString(36)}-${Math.floor(Math.random() * 2 ** 32).toString(36)}`;
}

/** Human-readable failure class for the owner console. Never invents success. */
export function describeOwnerError(error: unknown): {
  message: string;
  code: string;
  retryable: boolean;
} {
  const typed = error as Partial<OwnerApiError> | null;
  if (typed && typeof typed.status === 'number') {
    if (typed.status === 0) {
      return {
        message:
          typed.message ||
          'Шлюз недоступен: соединение потеряно. Ничего не применено.',
        code: String(typed.code ?? 'gateway_lost'),
        retryable: true,
      };
    }
    if (typed.code === 'last_owner') {
      return {
        message:
          'Нельзя убрать последнего владельца. Сначала назначьте другого, который уже входил в Rox.',
        code: 'last_owner',
        retryable: false,
      };
    }
    if (typed.status === 401 || typed.status === 403) {
      return {
        message: 'Доступ владельца не подтверждён. Раздел закрыт.',
        code: String(typed.code ?? 'forbidden'),
        retryable: false,
      };
    }
    if (typed.status === 404) {
      return {
        message: 'Объект не найден. Возможно, он уже удалён.',
        code: String(typed.code ?? 'not_found'),
        retryable: false,
      };
    }
    if (typed.code === 'account_busy') {
      return {
        message:
          'Очистка закрытого аккаунта ещё не закончена. Ничего не изменено, повторите команду позже.',
        code: 'account_busy',
        retryable: true,
      };
    }
    if (typed.status === 409) {
      return {
        message:
          'Версия объекта изменилась или команда уже выполнена. Обновите данные и повторите с тем же идентификатором команды.',
        code: String(typed.code ?? 'conflict'),
        retryable: true,
      };
    }
    return {
      message: typed.message || `Запрос отклонён (${typed.status})`,
      code: String(typed.code ?? 'unknown'),
      retryable:
        typed.status === 409 ||
        typed.status === 429 ||
        typed.status >= 500 ||
        (typed.retryable ?? false),
    };
  }
  if ((error as Error)?.name === 'AbortError') {
    return { message: 'Запрос отменён', code: 'aborted', retryable: true };
  }
  return {
    message: (error as Error)?.message || 'Неизвестная ошибка',
    code: 'unknown',
    retryable: false,
  };
}
