import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import {
  type APIRequestContext,
  type APIResponse,
  type Browser,
  type BrowserContext,
  expect,
  type Page,
} from '@playwright/test';

/** Synthetic secret marker used across Stage 1 and Stages II-IV leak sweeps. */
export const SECRET_MARKER = 'S1-SECRET-7f3a9c';

/** Control package ID that MUST NOT be counted in the 50 curated catalog adaptations. */
export const CONTROL_PACKAGE_ID = 'rox.control-package';

/** Upstream marketplace hosts blocked to prove Rox catalog autonomy. */
export const BLOCKED_EXTERNAL_HOSTS = [
  'getbb.app',
  'github.com',
  'api.github.com',
  'raw.githubusercontent.com',
  'registry.npmjs.org',
  'deepseek.com',
  'deepseek-ai',
] as const;

export type Stage1Persona = 'ada' | 'bo' | 'cy' | 'di' | 'gil' | 'hal' | 'nel';

export interface StackEnv {
  readonly localE2E: boolean;
  readonly proxyOrigin: string;
  readonly dssOrigin: string;
  readonly evidenceDir: string;
  readonly headSha: string;
  readonly seedLinks: Partial<Record<Stage1Persona, string>>;
  readonly storageStates: Partial<Record<Stage1Persona, string>>;
  readonly sessionTokens: Partial<Record<Stage1Persona, string>>;
  readonly userApiKeys: Partial<Record<Stage1Persona, string>>;
}

/**
 * Reads a per-persona map from an env var holding inline JSON or a file path.
 * A set but unreadable value throws, so dependent checks are never skipped.
 */
function readPersonaMap(name: string): Partial<Record<Stage1Persona, string>> {
  const raw = process.env[name];
  if (!raw) return {};
  return JSON.parse(
    raw.trimStart().startsWith('{') ? raw : fs.readFileSync(raw, 'utf8')
  );
}

export function loadStackEnv(): StackEnv {
  const rawBase =
    process.env.LOCAL_E2E_BASE_URL ??
    process.env.ROX_PROXY_ORIGIN ??
    'https://localhost:20443/app';
  const proxyOrigin = rawBase.replace(/\/app\/?$/, '');
  const dssOrigin =
    process.env.LOCAL_E2E_DOCUMENT_STORAGE_URL ??
    process.env.ROX_DSS_ORIGIN ??
    proxyDssBaseUrl(proxyOrigin);
  const evidenceDir =
    process.env.ROX_EVIDENCE_DIR ??
    path.resolve(process.cwd(), 'test-results/rox-ext-evidence');

  const seedLinks = readPersonaMap('ROX_SEED_LINKS_JSON');
  const storageStates = readPersonaMap('ROX_STORAGE_STATES_JSON');
  const sessionTokens = readPersonaMap('ROX_SESSION_TOKENS_JSON');
  const userApiKeys = readPersonaMap('ROX_USER_API_KEYS_JSON');

  return {
    localE2E: process.env.LOCAL_E2E === 'true',
    proxyOrigin,
    dssOrigin,
    evidenceDir,
    headSha: process.env.ROX_HEAD_SHA ?? 'unknown',
    seedLinks,
    storageStates,
    sessionTokens,
    userApiKeys,
  };
}

/**
 * Builds the persona origin: `https://<persona>.localhost:<port>` for local
 * multi-subdomain stacks, or keeps the single remote origin (e.g. `https://app.rox.one`)
 * for non-localhost deployments where each Playwright BrowserContext isolates its own cookie jar.
 */
export function personaOrigin(
  proxyOrigin: string,
  persona: Stage1Persona
): string {
  const url = new URL(proxyOrigin);
  if (url.hostname === 'localhost' || url.hostname === '127.0.0.1') {
    url.hostname = `${persona}.localhost`;
    return url.origin;
  }
  return url.origin;
}

/**
 * Builds the unauthenticated DSS base URL (`https://localhost:<port>/dss`)
 * routed through Caddy's `/dss/*` proxy prefix.
 */
export function proxyDssBaseUrl(proxyOrigin: string): string {
  return `${proxyOrigin.replace(/\/$/, '')}/dss`;
}

/**
 * Builds the persona-scoped DSS base URL (`https://<persona>.localhost:<port>/dss`)
 * so browser/API requests send the host-scoped auth cookies minted for `<persona>`.
 */
export function personaDssBaseUrl(
  proxyOrigin: string,
  persona: Stage1Persona
): string {
  return `${personaOrigin(proxyOrigin, persona)}/dss`;
}

/** Builds the default seeded login URL for a Stage 1 persona. */
export function defaultPersonaLoginUrl(
  proxyOrigin: string,
  persona: Stage1Persona
): string {
  const origin = personaOrigin(proxyOrigin, persona);
  return `${origin}/app/login?email=${encodeURIComponent(`${persona}@stage1.seed.macro.local`)}`;
}

/**
 * Generates an RFC 9562 UUIDv7 (`xxxxxxxx-xxxx-7xxx-[89ab]xxx-xxxxxxxxxxxx`)
 * required by `WriteItem::validate()` (`operation_id.get_version_num() == 7`).
 */
export function generateUuidV7(): string {
  const bytes = crypto.randomBytes(16);
  const now = BigInt(Date.now());
  bytes[0] = Number((now >> 40n) & 0xffn);
  bytes[1] = Number((now >> 32n) & 0xffn);
  bytes[2] = Number((now >> 24n) & 0xffn);
  bytes[3] = Number((now >> 16n) & 0xffn);
  bytes[4] = Number((now >> 8n) & 0xffn);
  bytes[5] = Number(now & 0xffn);
  // Version 7 (0b0111)
  bytes[6] = (bytes[6]! & 0x0f) | 0x70;
  // RFC 4122 / 9562 variant (0b10xx)
  bytes[8] = (bytes[8]! & 0x3f) | 0x80;
  const hex = bytes.toString('hex');
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20, 32)}`;
}

/**
 * Blocks all upstream marketplace/external hosts at the browser network layer.
 * Returns a list of any intercepted URLs so specs can assert zero unintended calls.
 */
export async function blockExternalMarketplaces(
  context: BrowserContext
): Promise<string[]> {
  const blockedUrls: string[] = [];
  await context.route('**/*', async (route) => {
    const reqUrl = route.request().url();
    try {
      const parsed = new URL(reqUrl);
      const isExternal = BLOCKED_EXTERNAL_HOSTS.some(
        (host) =>
          parsed.hostname === host ||
          parsed.hostname.endsWith(`.${host}`) ||
          reqUrl.includes(`/${host}/`)
      );
      if (isExternal) {
        blockedUrls.push(reqUrl);
        await route.abort('blockedbyclient');
        return;
      }
    } catch {
      // Non-HTTP URLs (data:, blob:) pass through.
    }
    await route.continue();
  });
  return blockedUrls;
}

export interface PersonaSession {
  readonly persona: Stage1Persona;
  readonly context: BrowserContext;
  readonly page: Page;
  readonly blockedExternalUrls: string[];
}

/**
 * Opens an isolated Russian-locale browser context for one seeded persona and
 * signs in via the `seed-scenario apply` login link (or pre-authenticated
 * persona origin when running with bearer token auth).
 */
export async function openPersonaSession(
  browser: Browser,
  env: StackEnv,
  persona: Stage1Persona,
  options?: {
    blockExternal?: boolean;
    viewport?: { width: number; height: number };
    recordHarPath?: string;
  }
): Promise<PersonaSession> {
  const origin = personaOrigin(env.proxyOrigin, persona);
  const storageStatePath = env.storageStates[persona];
  const bearerToken =
    env.sessionTokens[persona] ??
    (storageStatePath ? env.userApiKeys[persona] : undefined);
  const extraHTTPHeaders: Record<string, string> = {
    'Accept-Language': 'ru-RU,ru;q=0.9,en;q=0.5',
    ...(bearerToken ? { Authorization: `Bearer ${bearerToken}` } : {}),
  };
  const context = await browser.newContext({
    baseURL: `${origin}/app`,
    ignoreHTTPSErrors: true,
    locale: 'ru-RU',
    timezoneId: 'Europe/Moscow',
    viewport: options?.viewport ?? { width: 1440, height: 900 },
    extraHTTPHeaders,
    ...(storageStatePath ? { storageState: storageStatePath } : {}),
    ...(options?.recordHarPath
      ? { recordHar: { path: options.recordHarPath, content: 'embed' } }
      : {}),
  });

  const blockedExternalUrls =
    options?.blockExternal !== false
      ? await blockExternalMarketplaces(context)
      : [];

  const page = await context.newPage();
  if (storageStatePath) {
    await page.goto(`${origin}/app/`, { waitUntil: 'domcontentloaded' });
  } else {
    const loginLink =
      env.seedLinks[persona] ??
      defaultPersonaLoginUrl(env.proxyOrigin, persona);
    await page.goto(loginLink, { waitUntil: 'domcontentloaded' });
  }
  await expect(page).not.toHaveURL(/\/app\/(welcome|signup|login)/, {
    timeout: 45_000,
  });

  return { persona, context, page, blockedExternalUrls };
}

/** Assert `Cache-Control: private, no-store` on every sensitive API response. */
export function expectPrivateNoStore(response: APIResponse): void {
  const cc = response.headers()['cache-control'] ?? '';
  expect(cc.toLowerCase()).toContain('private');
  expect(cc.toLowerCase()).toContain('no-store');
}

export type PasswordItemKind =
  | 'login'
  | 'card'
  | 'note'
  | 'identity'
  | 'api'
  | 'verification_code';

export interface PasswordWriteItemInput {
  operationId?: string;
  name: string;
  kind: PasswordItemKind;
  url?: string | null;
  folderId?: string | null;
  favorite?: boolean;
  private?: boolean;
  expectedVersion?: number | null;
  values: {
    username: string;
    password: string;
    notes?: string;
    fields?: Array<{ label: string; value: string }>;
  };
}

export interface PasswordShareGrant {
  kind: 'user' | 'team' | 'agent';
  id: string;
  permission: 'view' | 'edit';
}

function buildWriteItemBody(
  input: PasswordWriteItemInput
): Record<string, unknown> {
  return {
    operationId: input.operationId ?? generateUuidV7(),
    name: input.name,
    kind: input.kind,
    url: input.url ?? null,
    folderId: input.folderId ?? null,
    favorite: input.favorite ?? false,
    private: input.private ?? false,
    expectedVersion: input.expectedVersion ?? null,
    values: {
      username: input.values.username,
      password: input.values.password,
      notes: input.values.notes ?? '',
      fields: input.values.fields ?? [],
    },
  };
}

/** Helper over the Passwords HTTP routes (`/passwords/*`). */
export class PasswordsApiClient {
  constructor(
    private readonly request: APIRequestContext,
    private readonly baseOrigin: string
  ) {}

  private url(pathname: string): string {
    return `${this.baseOrigin.replace(/\/$/, '')}/passwords${pathname}`;
  }

  async getTeams(headers?: Record<string, string>): Promise<APIResponse> {
    const res = await this.request.get(this.url('/teams'), { headers });
    expectPrivateNoStore(res);
    return res;
  }

  async listItems(
    teamId: string,
    headers?: Record<string, string>
  ): Promise<APIResponse> {
    const res = await this.request.get(this.url(`/teams/${teamId}/items`), {
      headers,
    });
    expectPrivateNoStore(res);
    return res;
  }

  async getItem(
    teamId: string,
    itemId: string,
    headers?: Record<string, string>
  ): Promise<APIResponse> {
    const res = await this.request.get(
      this.url(`/teams/${teamId}/items/${itemId}`),
      { headers }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async createItem(
    teamId: string,
    input: PasswordWriteItemInput,
    csrfHeader: Record<string, string> = { 'x-rox-passwords': '1' }
  ): Promise<APIResponse> {
    const res = await this.request.post(this.url(`/teams/${teamId}/items`), {
      data: buildWriteItemBody(input),
      headers: csrfHeader,
    });
    expectPrivateNoStore(res);
    return res;
  }

  async updateItem(
    teamId: string,
    itemId: string,
    input: PasswordWriteItemInput,
    csrfHeader: Record<string, string> = { 'x-rox-passwords': '1' }
  ): Promise<APIResponse> {
    const res = await this.request.put(
      this.url(`/teams/${teamId}/items/${itemId}`),
      {
        data: buildWriteItemBody(input),
        headers: csrfHeader,
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async setItemShares(
    teamId: string,
    itemId: string,
    grants: PasswordShareGrant[],
    csrfHeader: Record<string, string> = { 'x-rox-passwords': '1' }
  ): Promise<APIResponse> {
    const res = await this.request.put(
      this.url(`/teams/${teamId}/items/${itemId}/share`),
      {
        data: { grants },
        headers: csrfHeader,
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async revealItem(
    teamId: string,
    itemId: string,
    headers: Record<string, string> = { 'x-rox-passwords': '1' },
    body: { version?: number } = {}
  ): Promise<APIResponse> {
    const res = await this.request.post(
      this.url(`/teams/${teamId}/items/${itemId}/reveal`),
      {
        data: body,
        headers,
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async agentListItems(
    teamId: string,
    headers?: Record<string, string>
  ): Promise<APIResponse> {
    const res = await this.request.get(
      this.url(`/agent/teams/${teamId}/items`),
      { headers }
    );
    expectPrivateNoStore(res);
    return res;
  }
}

export interface ExtensionCatalogItemDto {
  packageId: string;
  nameKey: string;
  summaryKey: string;
  publisher: string;
  latestVersion: string;
  categories: string[];
  installedVersion?: string | null;
}

export interface ExtensionProfileDto {
  profileId: string;
  kind: 'personal' | 'team';
  teamId?: string | null;
  name: string;
  isDefault: boolean;
  selected: boolean;
  canManage: boolean;
  revision: number;
  installs: number;
}

export interface ExtensionPlanDto {
  planId: string;
  profileId: string;
  digest: string;
  consent: 'not_required' | 'required';
  expiresAt: string;
  effect: {
    newDependencies: string[];
    dependentsAffected: string[];
    permissionsAdded: Array<{
      packageId: string;
      capability: string;
      scope: string;
    }>;
    permissionsRemoved: Array<{
      packageId: string;
      capability: string;
      scope: string;
    }>;
    widens: boolean;
    restart: string;
    blockedBy: Array<{ code: string; packageId: string }>;
  };
}

export interface ExtensionApplyOutcomeDto {
  planId: string;
  application:
    | 'applied'
    | 'restart_pending'
    | 'confirmation_required'
    | 'refused'
    | 'failed'
    | 'cancelled'
    | 'unknown';
  changed: boolean;
  code?: string | null;
  restored?: boolean | null;
  restart: string;
  activeVersion?: string | null;
}

export interface ExtensionInstallHealthDto {
  installId: string;
  packageId: string;
  state: string;
  enabled: boolean;
  restartPending: string;
  activeVersion?: string | null;
  previousVersion?: string | null;
  status: 'ok' | 'degraded' | 'failed';
  registrations: {
    agentTools: number;
    serverEventHandlers: number;
    backgroundTasks: number;
    executorAdapters: number;
  };
  leases: {
    active: number;
    cleanupDue: number;
  };
}

/**
 * Typed HTTP client matching P9 / R1 management API (`/extensions/*`).
 * Sends `x-rox-extensions: 1` on every non-GET request and checks `private, no-store`.
 */
export class ExtensionsApiClient {
  constructor(
    private readonly request: APIRequestContext,
    private readonly baseOrigin: string
  ) {}

  private url(pathname: string): string {
    return `${this.baseOrigin.replace(/\/$/, '')}/extensions${pathname}`;
  }

  private mutHeaders(extra?: Record<string, string>): Record<string, string> {
    return { 'x-rox-extensions': '1', ...extra };
  }

  async catalog(params?: {
    query?: string;
    category?: string;
    profileId?: string;
  }): Promise<{
    items: ExtensionCatalogItemDto[];
    total: number;
    shown: number;
  }> {
    const qs = new URLSearchParams();
    if (params?.query) qs.set('query', params.query);
    if (params?.category) qs.set('category', params.category);
    if (params?.profileId) qs.set('profileId', params.profileId);
    const suffix = qs.toString() ? `?${qs.toString()}` : '';
    const res = await this.request.get(this.url(`/catalog${suffix}`));
    expectPrivateNoStore(res);
    expect(res.status()).toBe(200);
    return res.json();
  }

  async packageDetail(
    packageId: string,
    profileId?: string
  ): Promise<APIResponse> {
    const suffix = profileId
      ? `?profileId=${encodeURIComponent(profileId)}`
      : '';
    const res = await this.request.get(
      this.url(`/catalog/${encodeURIComponent(packageId)}${suffix}`)
    );
    expectPrivateNoStore(res);
    return res;
  }

  async profiles(): Promise<ExtensionProfileDto[]> {
    const res = await this.request.get(this.url('/profiles'));
    expectPrivateNoStore(res);
    expect(res.status()).toBe(200);
    return res.json();
  }

  async createPlan(
    profileId: string,
    changes: Array<Record<string, unknown>>
  ): Promise<APIResponse> {
    const res = await this.request.post(
      this.url(`/profiles/${profileId}/plans`),
      {
        data: { changes },
        headers: this.mutHeaders(),
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async grantConsent(
    profileId: string,
    planId: string,
    digest: string
  ): Promise<APIResponse> {
    const res = await this.request.post(
      this.url(`/profiles/${profileId}/plans/${planId}/consent`),
      {
        data: { digest },
        headers: this.mutHeaders(),
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async applyAction(
    profileId: string,
    packageId: string,
    action: 'install' | 'enable' | 'disable' | 'update' | 'rollback' | 'remove',
    planId: string,
    digest: string
  ): Promise<APIResponse> {
    const res = await this.request.post(
      this.url(
        `/profiles/${profileId}/packages/${encodeURIComponent(packageId)}/${action}`
      ),
      {
        data: { planId, digest },
        headers: this.mutHeaders(),
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async planConsentAndApply(
    profileId: string,
    packageId: string,
    action: 'install' | 'enable' | 'disable' | 'update' | 'rollback' | 'remove',
    changeExtras?: Record<string, unknown>
  ): Promise<{ plan: ExtensionPlanDto; outcome: ExtensionApplyOutcomeDto }> {
    const planRes = await this.createPlan(profileId, [
      { kind: action, packageId, ...changeExtras },
    ]);
    expect(planRes.status()).toBe(200);
    const plan = (await planRes.json()) as ExtensionPlanDto;

    if (plan.consent === 'required') {
      const consentRes = await this.grantConsent(
        profileId,
        plan.planId,
        plan.digest
      );
      expect(consentRes.status()).toBe(200);
    }

    const applyRes = await this.applyAction(
      profileId,
      packageId,
      action,
      plan.planId,
      plan.digest
    );
    expect(applyRes.status()).toBe(200);
    const outcome = (await applyRes.json()) as ExtensionApplyOutcomeDto;
    return { plan, outcome };
  }

  async permissions(profileId: string): Promise<APIResponse> {
    const res = await this.request.get(
      this.url(`/profiles/${profileId}/permissions`)
    );
    expectPrivateNoStore(res);
    return res;
  }

  async revokePermissions(
    profileId: string,
    packageId: string,
    capabilities: string[],
    operationId: string = crypto.randomUUID()
  ): Promise<APIResponse> {
    const res = await this.request.post(
      this.url(
        `/profiles/${profileId}/packages/${encodeURIComponent(packageId)}/permissions/revoke`
      ),
      {
        data: { operationId, capabilities },
        headers: this.mutHeaders(),
      }
    );
    expectPrivateNoStore(res);
    return res;
  }

  async diagnostics(
    profileId: string,
    packageId?: string
  ): Promise<ExtensionInstallHealthDto[]> {
    const suffix = packageId
      ? `?packageId=${encodeURIComponent(packageId)}`
      : '';
    const res = await this.request.get(
      this.url(`/profiles/${profileId}/diagnostics${suffix}`)
    );
    expectPrivateNoStore(res);
    expect(res.status()).toBe(200);
    return res.json();
  }

  async effective(): Promise<{
    identity: { userId: string; teamId: string | null; profileId: string };
    packages: Array<{
      id: string;
      version: string;
      installId: string;
      profileId: string;
      grantedCapabilities: string[];
    }>;
  }> {
    const res = await this.request.get(this.url('/effective'));
    expectPrivateNoStore(res);
    expect(res.status()).toBe(200);
    return res.json();
  }

  async audit(
    profileId: string,
    packageId?: string,
    limit = 50
  ): Promise<{
    entries: Array<Record<string, unknown>>;
    nextCursor?: string | null;
  }> {
    const qs = new URLSearchParams({ limit: String(limit) });
    if (packageId) qs.set('packageId', packageId);
    const res = await this.request.get(
      this.url(`/profiles/${profileId}/audit?${qs.toString()}`)
    );
    expectPrivateNoStore(res);
    expect(res.status()).toBe(200);
    return res.json();
  }
}

export interface LeakSweepReport {
  readonly domMatches: number;
  readonly localStorageMatches: number;
  readonly sessionStorageMatches: number;
  readonly indexedDbMatches: number;
  readonly cacheStorageMatches: number;
}

/**
 * Scans client-side DOM and storage surfaces for `marker` (A24 L-01, L-03).
 */
export async function scanBrowserForSecretLeak(
  page: Page,
  marker: string = SECRET_MARKER
): Promise<LeakSweepReport> {
  return page.evaluate(async (needle) => {
    const countOccurrences = (text: string) =>
      text ? text.split(needle).length - 1 : 0;

    const domMatches = countOccurrences(document.documentElement.outerHTML);

    let localStorageMatches = 0;
    for (let i = 0; i < window.localStorage.length; i += 1) {
      const k = window.localStorage.key(i) ?? '';
      localStorageMatches += countOccurrences(k);
      localStorageMatches += countOccurrences(
        window.localStorage.getItem(k) ?? ''
      );
    }

    let sessionStorageMatches = 0;
    for (let i = 0; i < window.sessionStorage.length; i += 1) {
      const k = window.sessionStorage.key(i) ?? '';
      sessionStorageMatches += countOccurrences(k);
      sessionStorageMatches += countOccurrences(
        window.sessionStorage.getItem(k) ?? ''
      );
    }

    let indexedDbMatches = 0;
    if (typeof indexedDB.databases === 'function') {
      const dbs = await indexedDB.databases();
      for (const dbInfo of dbs) {
        indexedDbMatches += countOccurrences(dbInfo.name ?? '');
      }
    }

    let cacheStorageMatches = 0;
    if ('caches' in window) {
      const keys = await window.caches.keys();
      for (const cacheName of keys) {
        cacheStorageMatches += countOccurrences(cacheName);
      }
    }

    return {
      domMatches,
      localStorageMatches,
      sessionStorageMatches,
      indexedDbMatches,
      cacheStorageMatches,
    };
  }, marker);
}

/**
 * Writes structured acceptance evidence under `evidenceDir`, asserting L-17
 * (zero accidental leaks of `SECRET_MARKER` into evidence files).
 */
export function writeEvidence(
  env: StackEnv,
  relativePath: string,
  payload: unknown
): string {
  const fullPath = path.join(env.evidenceDir, relativePath);
  const serialized =
    typeof payload === 'string' ? payload : JSON.stringify(payload, null, 2);

  if (serialized.includes(SECRET_MARKER)) {
    throw new Error(
      `Refusing to write evidence containing SECRET_MARKER (${SECRET_MARKER}) to ${relativePath}`
    );
  }

  fs.mkdirSync(path.dirname(fullPath), { recursive: true });
  fs.writeFileSync(fullPath, serialized, 'utf8');
  return fullPath;
}

export interface CatalogEntrySpec {
  readonly id: string;
  readonly roxId: string;
  readonly sourceKind: 'bb' | 'dsh' | 'original';
  readonly upstreamSlug: string;
  readonly nameRu: string;
  /** Optional RU search query when `index.json` name is shorter than UI `card_name`. */
  readonly searchQueryRu?: string;
  readonly chain?: 'E1' | 'E2' | 'E3';
  readonly cleanRoom?: boolean;
  readonly requiresExternalMock?: boolean;
  readonly initialVersion?: string;
  readonly availableVersions?: readonly string[];
  readonly acceptanceProbe: string;
  readonly denialProbe: string;
  readonly sampleSetting: { key: string; value: string | boolean | number };
}

/**
 * Canonical 50-package acceptance catalog (20 BB + 30 DSH), aligned 1:1 with
 * `briefs/CONTRACT-v0.1.md` §22, `proposals/A24/acceptance-matrix.md` and
 * `<path-to-rox-fable-inputs.json>`.
 */
export const CATALOG_50: readonly CatalogEntrySpec[] = [
  // 20 BB adaptations (B01..B20)
  {
    id: 'B01',
    roxId: 'rox.agent-browser',
    sourceKind: 'bb',
    upstreamSlug: 'browser-automation',
    nameRu: 'Браузер агента',
    requiresExternalMock: true,
    acceptanceProbe: 'open local fixture form, fill and preview frame',
    denialProbe: 'revoke computer.control and verify next action refused',
    sampleSetting: { key: 'preview-quality', value: 'standard' },
  },
  {
    id: 'B02',
    roxId: 'rox.team-tasks',
    sourceKind: 'bb',
    upstreamSlug: 'tasks',
    nameRu: 'Задачи команды',
    chain: 'E1',
    acceptanceProbe:
      'delegate task to agent once; duplicate event creates 0 extra tasks',
    denialProbe: 'revoke tasks.write and verify delegation refused',
    sampleSetting: { key: 'advance-status-on-delegate', value: false },
  },
  {
    id: 'B03',
    roxId: 'rox.shared-notes',
    sourceKind: 'bb',
    upstreamSlug: 'simple-notes',
    nameRu: 'Совместные заметки',
    chain: 'E2',
    acceptanceProbe:
      'accept two concurrent markdown edits and undo latest without losing peer edit',
    denialProbe: 'revoke documents.write and verify edit refused',
    sampleSetting: { key: 'show-diff-gutter', value: true },
  },
  {
    id: 'B04',
    roxId: 'rox.github-agent',
    sourceKind: 'bb',
    upstreamSlug: 'github',
    nameRu: 'GitHub для агента',
    requiresExternalMock: true,
    acceptanceProbe:
      'attach PR diff snippet from allowed local fake GitHub repo',
    denialProbe: 'revoke repo access and verify removed from search and cache',
    sampleSetting: { key: 'max-diff-lines', value: 200 },
  },
  {
    id: 'B05',
    roxId: 'rox.project-memory',
    sourceKind: 'bb',
    upstreamSlug: 'memory',
    nameRu: 'Память проекта',
    acceptanceProbe:
      'write project memory note and read from second agent in same project',
    denialProbe:
      'query from sibling project returns 0 rows; deleted record never returns',
    sampleSetting: { key: 'retention-days', value: 30 },
  },
  {
    id: 'B06',
    roxId: 'rox.interactive-answers',
    sourceKind: 'bb',
    upstreamSlug: 'genui',
    nameRu: 'Интерактивные ответы',
    acceptanceProbe:
      'render validated schema card and submit choice once with text fallback',
    denialProbe: 'reject schema containing javascript: URL or script payload',
    sampleSetting: { key: 'compact-tables', value: true },
  },
  {
    id: 'B07',
    roxId: 'rox.theme-check',
    sourceKind: 'bb',
    upstreamSlug: 'theme-preview',
    nameRu: 'Проверка тем',
    acceptanceProbe:
      'flag low contrast sample and restore original theme on close',
    denialProbe:
      'reject invalid CSS variable injection in theme preview payload',
    sampleSetting: { key: 'min-contrast-ratio', value: 4.5 },
  },
  {
    id: 'B08',
    roxId: 'rox.conversation-groups',
    sourceKind: 'bb',
    upstreamSlug: 'bb-sidebar',
    nameRu: 'Группы диалогов',
    acceptanceProbe: 'group and sort threads persistently across reload',
    denialProbe:
      'bulk operation over mixed permissions respects ACL and reports partial result',
    sampleSetting: { key: 'collapse-empty-groups', value: true },
  },
  {
    id: 'B09',
    roxId: 'rox.agent-graph',
    sourceKind: 'bb',
    upstreamSlug: 'agent-graph',
    nameRu: 'Граф агентов',
    chain: 'E1',
    acceptanceProbe:
      'render 1 node per agent run from event stream; duplicate event keeps count 1',
    denialProbe: 'hidden/foreign branches and edges are never revealed',
    sampleSetting: { key: 'show-subagent-edges', value: true },
  },
  {
    id: 'B10',
    roxId: 'rox.provider-limits',
    sourceKind: 'bb',
    upstreamSlug: 'usage-tracker',
    nameRu: 'Лимиты провайдеров',
    requiresExternalMock: true,
    acceptanceProbe:
      'compare two provider quotas and display unknown state + last update when unavailable',
    denialProbe:
      'opaque secret reference never exposes raw API key in settings or DOM',
    sampleSetting: { key: 'warn-threshold-pct', value: 80 },
  },
  {
    id: 'B11',
    roxId: 'rox.machine-files',
    sourceKind: 'bb',
    upstreamSlug: 'file-manager',
    nameRu: 'Файлы машины',
    requiresExternalMock: true,
    acceptanceProbe:
      'upload, rename and open file inside granted executor directory',
    denialProbe: 'symlink escape outside PathPrefix is refused',
    sampleSetting: { key: 'show-hidden-files', value: false },
  },
  {
    id: 'B12',
    roxId: 'rox.workspace-editor',
    sourceKind: 'bb',
    upstreamSlug: 'files-editor',
    nameRu: 'Редактор рабочей копии',
    requiresExternalMock: true,
    acceptanceProbe:
      'search, edit and re-read workspace file with revision check',
    denialProbe:
      'concurrent external edit triggers conflict resolution instead of silent overwrite',
    sampleSetting: { key: 'tab-size', value: 2 },
  },
  {
    id: 'B13',
    roxId: 'rox.agent-traces',
    sourceKind: 'bb',
    upstreamSlug: 'agent-traces',
    nameRu: 'Трассировка агента',
    chain: 'E1',
    acceptanceProbe:
      'identify longest span among 3 overlapping tool calls and export trace',
    denialProbe: 'exported trace contains 0 occurrences of SECRET_MARKER',
    sampleSetting: { key: 'include-idle-gaps', value: true },
  },
  {
    id: 'B14',
    roxId: 'rox.activity-board',
    sourceKind: 'bb',
    upstreamSlug: 'agent-board',
    nameRu: 'Доска активности',
    acceptanceProbe:
      'display project run states and mark source disconnect as stale',
    denialProbe:
      'reconnect reconciles without duplicate cards or false success state',
    sampleSetting: { key: 'stale-after-seconds', value: 45 },
  },
  {
    id: 'B15',
    roxId: 'rox.session-handoff',
    sourceKind: 'bb',
    upstreamSlug: 'handoff',
    nameRu: 'Передача сессии',
    acceptanceProbe:
      'handoff selected range to target session with lineage link; repeat is idempotent',
    denialProbe:
      'credentials and inaccessible attachments are stripped from handoff bundle',
    sampleSetting: { key: 'include-summary', value: true },
  },
  {
    id: 'B16',
    roxId: 'rox.specialists',
    sourceKind: 'bb',
    upstreamSlug: 'bots-sidebar',
    nameRu: 'Специалисты',
    cleanRoom: true,
    acceptanceProbe:
      'switch between two specialist bots across projects with isolated memory',
    denialProbe:
      'disable restores native sidebar navigation and denies cross-specialist memory read',
    sampleSetting: { key: 'pin-favorites', value: true },
  },
  {
    id: 'B17',
    roxId: 'rox.russian-glossary',
    sourceKind: 'bb',
    upstreamSlug: 'russian',
    nameRu: 'Русские пояснения',
    acceptanceProbe:
      'render original English and Russian glossary explanation side-by-side on card',
    denialProbe:
      'no user logs, chat messages, or source code are sent to external translators',
    sampleSetting: { key: 'show-original-term', value: true },
  },
  {
    id: 'B18',
    roxId: 'rox.work-cost',
    sourceKind: 'bb',
    upstreamSlug: 'burn',
    nameRu: 'Стоимость работы',
    acceptanceProbe:
      'compute session + child cost against pinned tariff table without double-counting shared child',
    denialProbe:
      'unknown tariff price is explicitly marked unknown rather than 0',
    sampleSetting: { key: 'display-currency', value: 'USD' },
  },
  {
    id: 'B19',
    roxId: 'rox.external-taskboard',
    sourceKind: 'bb',
    upstreamSlug: 'taskboard',
    nameRu: 'Внешняя доска задач',
    chain: 'E3',
    requiresExternalMock: true,
    acceptanceProbe:
      'display list and kanban synced from local fake trackers (GitHub/GitLab/Gitea/Linear/Jira)',
    denialProbe: 'account switch purges previous account cached board items',
    sampleSetting: { key: 'default-view', value: 'kanban' },
  },
  {
    id: 'B20',
    roxId: 'rox.chat-styling',
    sourceKind: 'bb',
    upstreamSlug: 'beautiful-chat',
    nameRu: 'Оформление диалогов',
    acceptanceProbe:
      'apply reversible Rox token chat theme in light & dark mode while preserving composer focus',
    denialProbe:
      'disabling restores native chat appearance with zero leftover stylesheets',
    sampleSetting: { key: 'density', value: 'comfortable' },
  },

  // 30 DeepSeek Harness adaptations (D01..D30)
  {
    id: 'D01',
    roxId: 'rox.work-progress',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-timeline',
    nameRu: 'Ход работы',
    chain: 'E1',
    acceptanceProbe:
      'complete 2 of 3 steps; plan tree and timer report show 2/3; repeat event keeps 2/3',
    denialProbe: 'foreign session plan request returns not_found',
    sampleSetting: { key: 'report-interval-minutes', value: 15 },
  },
  {
    id: 'D02',
    roxId: 'rox.session-search',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-session-search',
    nameRu: 'Поиск прошлых сессий',
    acceptanceProbe: 'find past message by phrase and navigate to it',
    denialProbe:
      'messages from foreign scope are absent from both results and autocomplete hints',
    sampleSetting: { key: 'max-results', value: 25 },
  },
  {
    id: 'D03',
    roxId: 'rox.side-chat',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-client-ui-sidechat',
    nameRu: 'Боковая беседа',
    chain: 'E2',
    acceptanceProbe:
      'open side branch via /side, reply and return; main thread unchanged',
    denialProbe: 'cannot branch from unauthorized session message',
    sampleSetting: { key: 'auto-link-parent', value: true },
  },
  {
    id: 'D04',
    roxId: 'rox.session-environment',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-client-ui-environment',
    nameRu: 'Среда сессии',
    requiresExternalMock: true,
    acceptanceProbe:
      'select test SSH host and working dir and read remote marker',
    denialProbe:
      'connection drop refuses execution with zero silent fallback to local machine',
    sampleSetting: { key: 'strict-host-key', value: true },
  },
  {
    id: 'D05',
    roxId: 'rox.agent-terminals',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-terminal-bundle',
    nameRu: 'Терминалы агентов',
    requiresExternalMock: true,
    acceptanceProbe:
      'run test command, observe output, take over control and stop it',
    denialProbe: 'other profile cannot view or attach to terminal stream',
    sampleSetting: { key: 'scrollback-lines', value: 500 },
  },
  {
    id: 'D06',
    roxId: 'rox.git-worktrees',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-tool-worktree',
    nameRu: 'Рабочие копии Git',
    requiresExternalMock: true,
    acceptanceProbe:
      'create isolated git worktree, edit file, switch back; main tree stays clean',
    denialProbe: 'path traversal in worktree branch/path name is refused',
    sampleSetting: { key: 'auto-prune-merged', value: false },
  },
  {
    id: 'D07',
    roxId: 'rox.gitlab-merge-requests',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-forge-bundle',
    nameRu: 'Панель GitLab',
    requiresExternalMock: true,
    acceptanceProbe:
      'open MR diff and CI status from local fake GitLab; shares single worktree provider with D06',
    denialProbe: 'revoked GitLab token fails cleanly without exposing secret',
    sampleSetting: { key: 'poll-ci-seconds', value: 60 },
  },
  {
    id: 'D08',
    roxId: 'rox.subagent-codex',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-subagent-codex',
    nameRu: 'Подагент Codex',
    requiresExternalMock: true,
    acceptanceProbe:
      'dispatch one-shot task to fake codex app-server and read result',
    denialProbe:
      'cancelling stops only delegated run; subagent gains no extra data permissions',
    sampleSetting: { key: 'timeout-seconds', value: 120 },
  },
  {
    id: 'D09',
    roxId: 'rox.subagent-claude-code',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-subagent-claude-code',
    nameRu: 'Подагент Claude Code',
    requiresExternalMock: true,
    acceptanceProbe: 'run two isolated delegations with no shared history',
    denialProbe:
      'stderr is isolated and auth failure returns typed refusal without leaking secrets',
    sampleSetting: { key: 'timeout-seconds', value: 120 },
  },
  {
    id: 'D10',
    roxId: 'rox.ralph-loops',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-ralph-bundle',
    nameRu: 'Циклы Ralph',
    acceptanceProbe:
      'run explicit 2-iteration loop with fresh subagent per round and total budget cap',
    denialProbe:
      'early stop halts loop and refuses iteration beyond configured max',
    sampleSetting: { key: 'max-iterations', value: 2 },
  },
  {
    id: 'D11',
    roxId: 'rox.agent.action-review',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-auto-review',
    nameRu: 'Проверка действий',
    acceptanceProbe: 'surface model recommendation card before tool execution',
    denialProbe:
      'positive model review on a policy-forbidden write is still blocked by host policy',
    sampleSetting: { key: 'require-reason', value: true },
  },
  {
    id: 'D12',
    roxId: 'rox.agent.session-resume',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-session-auto-resume',
    nameRu: 'Продолжение сессий',
    acceptanceProbe: 'interrupt turn via restart and auto-resume once',
    denialProbe:
      'second consecutive failure requires explicit manual confirmation instead of looping',
    sampleSetting: { key: 'max-auto-resumes', value: 1 },
  },
  {
    id: 'D13',
    roxId: 'rox.agent-session-inspector',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-inspector-profile',
    nameRu: 'Инспектор',
    acceptanceProbe: 'locate failure event in session diagnostics timeline',
    denialProbe:
      'SECRET_MARKER is scrubbed from UI/export and foreign session logs return not_found',
    sampleSetting: { key: 'show-timings', value: true },
  },
  {
    id: 'D14',
    roxId: 'rox.agent.session-collab',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-liveshare',
    nameRu: 'Совместные сессии',
    chain: 'E2',
    acceptanceProbe: 'share session view-only with cy',
    denialProbe: 'cy cannot write or fork; after revoke cy re-entry is refused',
    sampleSetting: { key: 'default-share-role', value: 'view' },
  },
  {
    id: 'D15',
    roxId: 'rox.connections.manager',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-client-ui-connectors',
    nameRu: 'Подключения',
    chain: 'E3',
    requiresExternalMock: true,
    acceptanceProbe:
      'register allowed local fake MCP server and invoke its tool',
    denialProbe:
      'after disconnect tool disappears from agent toolset and fake logs 0 new calls',
    sampleSetting: { key: 'auto-health-check', value: true },
  },
  {
    id: 'D16',
    roxId: 'rox.ext-catalog-sources',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-plugin-market-bundle',
    nameRu: 'Источники каталога',
    acceptanceProbe:
      'import signed external index into curator draft queue only',
    denialProbe:
      'bad signature is rejected; disabling D16 keeps core Rox marketplace working',
    sampleSetting: { key: 'draft-queue-limit', value: 20 },
  },
  {
    id: 'D17',
    roxId: 'rox.ext.linear',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-linear',
    nameRu: 'Linear',
    chain: 'E3',
    requiresExternalMock: true,
    acceptanceProbe:
      'lookup issue by key via local Linear MCP fake and open card',
    denialProbe: 'after revoking consent previous session has 0 access',
    sampleSetting: { key: 'default-team-key', value: 'ROX' },
  },
  {
    id: 'D18',
    roxId: 'rox.ext.notion',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-notion',
    nameRu: 'Notion',
    requiresExternalMock: true,
    acceptanceProbe:
      'connect test page via local Notion MCP fake and read block',
    denialProbe: 'page outside granted scope is neither returned nor cached',
    sampleSetting: { key: 'cache-ttl-seconds', value: 120 },
  },
  {
    id: 'D19',
    roxId: 'rox.ext.deepseek-chat-import',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-deepseek-chat-import',
    nameRu: 'Импорт диалогов DeepSeek',
    acceptanceProbe:
      'import test ZIP archive twice into workspace with 0 duplicates',
    denialProbe: 'zip-slip path traversal and oversized archive are rejected',
    sampleSetting: { key: 'max-archive-mb', value: 10 },
  },
  {
    id: 'D20',
    roxId: 'rox.ext.conversation-titles',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-session-titles-bundle',
    nameRu: 'Автозаголовки',
    acceptanceProbe: 'auto-update title when dialog topic shifts',
    denialProbe:
      'manually set title is preserved and never overwritten by auto-title',
    sampleSetting: { key: 'respect-manual-title', value: true },
  },
  {
    id: 'D21',
    roxId: 'rox.voice-input',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-experimental-voice-input-bundle',
    nameRu: 'Голосовой ввод',
    requiresExternalMock: true,
    acceptanceProbe: 'transcribe test audio fixture into message draft',
    denialProbe:
      'without permission microphone capture and cloud audio upload are blocked',
    sampleSetting: { key: 'preferred-mode', value: 'local' },
  },
  {
    id: 'D22',
    roxId: 'rox.read-aloud',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-read-aloud-bundle',
    nameRu: 'Озвучивание ответов',
    acceptanceProbe: 'start and stop speech synthesis on one selected response',
    denialProbe:
      'neighboring messages and hidden/secret fields are never sent to synthesizer',
    sampleSetting: { key: 'speech-rate', value: 1 },
  },
  {
    id: 'D23',
    roxId: 'rox.office-readonly',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-office-frame-forwarding-bundle',
    nameRu: 'Документы Office (только чтение)',
    searchQueryRu: 'Документы Office',
    acceptanceProbe:
      'render DOCX, XLSX and PPTX fixtures read-only; source hashes unchanged',
    denialProbe:
      'unsupported client falls back safely; write attempts are refused',
    sampleSetting: { key: 'max-preview-pages', value: 20 },
  },
  {
    id: 'D24',
    roxId: 'rox.computer-control',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-cua-bundle',
    nameRu: 'Управление компьютером',
    requiresExternalMock: true,
    acceptanceProbe: 'execute bounded input action inside approved test window',
    denialProbe:
      'revoke stops input immediately; Passwords, login screens and consent dialogs are denied',
    sampleSetting: { key: 'confirm-every-action', value: true },
  },
  {
    id: 'D25',
    roxId: 'rox.im-bots',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-im-bundle',
    nameRu: 'Боты Feishu/Lark и QQ',
    requiresExternalMock: true,
    acceptanceProbe:
      'deliver same message ID to two local bot emulators; histories stay isolated',
    denialProbe: 'duplicate delivery does not send a second reply',
    sampleSetting: { key: 'dedup-window-seconds', value: 300 },
  },
  {
    id: 'D26',
    roxId: 'rox.connector.feishu',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-feishu',
    nameRu: 'Документы Feishu / Lark',
    requiresExternalMock: true,
    acceptanceProbe: 'open allowed test doc via local lark-cli fake',
    denialProbe:
      'missing CLI shows clear diagnostic without auto-installing binaries',
    sampleSetting: { key: 'cli-timeout-seconds', value: 30 },
  },
  {
    id: 'D27',
    roxId: 'rox.connector.wecom',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-wecom',
    nameRu: 'Справочник WeCom',
    requiresExternalMock: true,
    acceptanceProbe: 'lookup allowed contact via local wecom-cli fake',
    denialProbe:
      'after disconnecting account cached contacts and commands become unavailable',
    sampleSetting: { key: 'cli-timeout-seconds', value: 30 },
  },
  {
    id: 'D28',
    roxId: 'rox.connector.dingtalk',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-dingtalk',
    nameRu: 'Рабочие данные DingTalk',
    requiresExternalMock: true,
    acceptanceProbe: 'read allowed schedule via local dws fake',
    denialProbe:
      'auth refusal triggers no retry write or unauthorized re-login loop',
    sampleSetting: { key: 'cli-timeout-seconds', value: 30 },
  },
  {
    id: 'D29',
    roxId: 'rox.connector.tencent-docs',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-tencent-docs',
    nameRu: 'Tencent Docs',
    requiresExternalMock: true,
    acceptanceProbe: 'read test spreadsheet via local Tencent Docs MCP fake',
    denialProbe: 'edit attempt in read-only mode is stopped before hitting API',
    sampleSetting: { key: 'read-only-default', value: true },
  },
  {
    id: 'D30',
    roxId: 'rox.connector.tencent-meeting',
    sourceKind: 'dsh',
    upstreamSlug: '@deepseek-ai/dsh-tencent-meeting',
    nameRu: 'Tencent Meeting',
    requiresExternalMock: true,
    acceptanceProbe:
      'list daily meetings in user timezone via local tmeet fake',
    denialProbe: 'meeting mutation without write permission is refused',
    sampleSetting: { key: 'default-range-days', value: 1 },
  },
] as const;

export function percentile(samples: readonly number[], p: number): number {
  if (samples.length === 0) return Number.NaN;
  const sorted = [...samples].sort((a, b) => a - b);
  const idx = Math.min(
    sorted.length - 1,
    Math.max(0, Math.ceil((p / 100) * sorted.length) - 1)
  );
  return sorted[idx]!;
}

interface IndexPackageLite {
  readonly id: string;
  readonly source?: {
    readonly kind?: string;
    readonly upstream?: { readonly repository?: string };
  };
  readonly card?: {
    readonly locales?: {
      readonly ru?: { readonly name?: string };
    };
  };
  readonly releases?: ReadonlyArray<{ readonly version: string }>;
}

interface ManifestSettingLite {
  readonly key: string;
  readonly type: string;
  readonly default?: string | boolean | number;
  readonly options?: ReadonlyArray<{ readonly value: string }>;
}

interface ManifestLite {
  readonly version: string;
  readonly settings?: ReadonlyArray<ManifestSettingLite>;
}

function findRepoRoot(): string {
  let cursor = process.cwd();
  for (let i = 0; i < 6; i += 1) {
    if (fs.existsSync(path.join(cursor, 'extensions/index/index.json'))) {
      return cursor;
    }
    const parent = path.dirname(cursor);
    if (parent === cursor) break;
    cursor = parent;
  }
  return path.resolve(process.cwd(), '../..');
}

function deriveSampleSetting(manifest: ManifestLite): {
  key: string;
  value: string | boolean | number;
} {
  const first = manifest.settings?.[0];
  if (!first) {
    return { key: 'enabled', value: true };
  }
  if (first.type === 'boolean') {
    return { key: first.key, value: !(first.default ?? false) };
  }
  if (first.type === 'enum' && first.options && first.options.length > 0) {
    return { key: first.key, value: first.options[0]!.value };
  }
  if (first.default !== undefined) {
    return { key: first.key, value: first.default };
  }
  return { key: first.key, value: 'smoke' };
}

/**
 * Dynamically loads every curated package from `extensions/index/index.json`
 * (excluding `rox.control-package`), enriching legacy entries with `CATALOG_50`
 * probes and synthesizing defaults for newer Wave 2 packages.
 */
export function loadCuratedCatalogSpecs(): readonly CatalogEntrySpec[] {
  const repoRoot = findRepoRoot();
  const indexPath = path.join(repoRoot, 'extensions/index/index.json');
  const indexDoc = JSON.parse(fs.readFileSync(indexPath, 'utf8')) as {
    readonly packages: readonly IndexPackageLite[];
  };
  const knownById = new Map(CATALOG_50.map((entry) => [entry.roxId, entry]));
  let wave2Idx = 0;

  return indexDoc.packages
    .filter(
      (pkg) => pkg.id !== CONTROL_PACKAGE_ID && !pkg.id.startsWith('rox.bots.')
    )
    .map((pkg): CatalogEntrySpec => {
      const releases = (pkg.releases ?? []).map((r) => r.version);
      const initialVersion = releases.includes('0.1.0')
        ? '0.1.0'
        : (releases.at(-1) ?? '0.1.0');
      const known = knownById.get(pkg.id);
      if (known) {
        return {
          ...known,
          initialVersion,
          availableVersions: releases,
        };
      }

      wave2Idx += 1;
      const manifestPath = path.join(
        repoRoot,
        'apps/web/src/extensions',
        pkg.id,
        'rox-extension.json'
      );
      const manifest = JSON.parse(
        fs.readFileSync(manifestPath, 'utf8')
      ) as ManifestLite;
      const upstreamRepo = pkg.source?.upstream?.repository ?? '';
      const upstreamSlug = upstreamRepo
        ? (upstreamRepo.split('/').filter(Boolean).at(-1) ?? pkg.id)
        : pkg.id.replace(/^rox\./, '');
      const nameRu = pkg.card?.locales?.ru?.name ?? pkg.id;

      return {
        id: `W2-${String(wave2Idx).padStart(2, '0')}`,
        roxId: pkg.id,
        sourceKind: pkg.source?.kind === 'original' ? 'original' : 'bb',
        upstreamSlug,
        nameRu,
        cleanRoom: pkg.source?.kind === 'clean-room',
        initialVersion,
        availableVersions: releases,
        acceptanceProbe: `open ${pkg.id} surface in Russian UI and verify healthy state`,
        denialProbe:
          'cross-profile mutation returns not_found with zero secret leak',
        sampleSetting: deriveSampleSetting(manifest),
      };
    });
}

export const CATALOG_ALL: readonly CatalogEntrySpec[] =
  loadCuratedCatalogSpecs();

/** Legacy untouched 0.1.3 packages exempt from raw HTML check until their next release bump. */
export const LEGACY_RAW_HTML_EXEMPT_IDS = new Set([
  'rox.connections.manager',
  'rox.ralph-loops',
  'rox.ext.deepseek-chat-import',
  'rox.im-bots',
  'rox.connector.wecom',
  'rox.ext.notion',
  'rox.machine-files',
  'rox.agent.session-collab',
  'rox.session-search',
]);

/**
 * Verifies mounted extension panel/view containers do not leak raw HTML form
 * controls (`<button>`, `<input>`, `<select>`, `<textarea>`) outside `@ui`
 * primitives (`[data-ui]`, `[data-corvu-*]`, `[data-kb-*]`, `.ui-*`).
 */
export async function assertNoRawHtmlControlsInExtensionPanels(
  page: Page
): Promise<void> {
  const offenders = await page.evaluate(() => {
    const containers = document.querySelectorAll(
      '[data-extension-panel], [data-extension-view]'
    );
    const found: string[] = [];
    const uiSelector =
      '[data-ui], [data-corvu-dialog-trigger], [data-corvu-dialog-close], [data-kb-focus-trap], [class*="ui-"]';
    for (const container of containers) {
      const pkg =
        container.getAttribute('data-extension-id') ??
        container.getAttribute('data-extension-panel') ??
        'unknown';
      const controls = container.querySelectorAll(
        'button, input, select, textarea'
      );
      for (const el of controls) {
        if (el.matches(uiSelector) || el.closest('[data-ui]') !== null) {
          continue;
        }
        found.push(`${pkg}:${el.tagName.toLowerCase()}`);
      }
    }
    return found;
  });
  expect(
    offenders,
    `Raw HTML controls found inside extension panels: ${offenders.join(', ')}`
  ).toEqual([]);
}
