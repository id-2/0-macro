// Client-side server-form validation ported from DeepSeek Harness
// `@deepseek-ai/dsh-client-ui-connectors/src/server-form.ts` (MIT, Copyright (c) 2026 DeepSeek,
// rev da0d9842537f4ce472691d53ad9467eaa5a0b0a8). Notices: extensions/rox.connections.manager/NOTICE.

export type AuthKind = 'none' | 'oauth' | 'token';
export type TransportKind = 'streamable-http' | 'stdio';

export interface DraftHeader {
  readonly key: string;
  readonly value: string;
  readonly secret: boolean;
  readonly secretRef?: string;
}

export interface ServerDraft {
  readonly name: string;
  readonly transport: TransportKind;
  readonly url: string;
  readonly headers: readonly DraftHeader[];
  readonly auth: AuthKind;
  readonly token: string;
  readonly tokenRef?: string;
  readonly clientId: string;
  readonly scope: string;
}

export type DraftProblem =
  | 'name-invalid'
  | 'name-taken'
  | 'name-oauth'
  | 'stdio-unsupported'
  | 'url-invalid'
  | 'host-not-allowed'
  | 'row-key-missing'
  | 'row-key-reserved'
  | 'row-key-duplicate'
  | 'row-secret-missing'
  | 'token-missing'
  | 'authorization-header';

const SERVER_NAME = /^[A-Za-z0-9_-]{1,32}$/;
const OAUTH_NAME = /^[a-z][a-z0-9-]*$/;
const EXPRESSION_KEY = '__jsExpr';
const IPV4_RE = /^\d{1,3}(\.\d{1,3}){3}$/;

export function emptyDraft(): ServerDraft {
  return {
    name: '',
    transport: 'streamable-http',
    url: '',
    headers: [],
    auth: 'none',
    token: '',
    clientId: '',
    scope: '',
  };
}

export function credentialRef(server: string, field: string): string {
  return `MCP_${server}_${field}`.toUpperCase().replace(/[^A-Z0-9_]/g, '_');
}

export function hostMatchesPattern(host: string, pattern: string): boolean {
  const h = host.trim().toLowerCase();
  const p = pattern.trim().toLowerCase();
  if (!p) return false;
  if (p.startsWith('*.')) {
    const suffix = p.slice(1); // includes leading dot
    if (!h.endsWith(suffix)) return false;
    const prefix = h.slice(0, h.length - suffix.length);
    return prefix.length > 0 && !prefix.includes('.');
  }
  return h === p;
}

export function isHostAllowed(
  rawUrl: string,
  allowedHosts: readonly string[],
  allowLoopbackForTest = false
):
  | { ok: true; host: string }
  | { ok: false; problem: 'url-invalid' | 'host-not-allowed' } {
  let parsed: URL;
  try {
    parsed = new URL(rawUrl.trim());
  } catch {
    return { ok: false, problem: 'url-invalid' };
  }
  if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
    return { ok: false, problem: 'url-invalid' };
  }
  if (parsed.username !== '' || parsed.password !== '') {
    return { ok: false, problem: 'url-invalid' };
  }
  const host = parsed.hostname.toLowerCase();
  const isIp = IPV4_RE.test(host) || host.includes(':');
  if (!allowLoopbackForTest) {
    if (parsed.protocol !== 'https:')
      return { ok: false, problem: 'host-not-allowed' };
    if (
      isIp ||
      host === 'localhost' ||
      host.endsWith('.localhost') ||
      host.endsWith('.local') ||
      host.endsWith('.internal')
    ) {
      return { ok: false, problem: 'host-not-allowed' };
    }
  } else {
    if (parsed.protocol === 'http:' && host !== '127.0.0.1') {
      return { ok: false, problem: 'host-not-allowed' };
    }
    if (isIp && host !== '127.0.0.1') {
      return { ok: false, problem: 'host-not-allowed' };
    }
  }
  if (
    allowedHosts.length > 0 &&
    !allowedHosts.some((p) => hostMatchesPattern(host, p))
  ) {
    return { ok: false, problem: 'host-not-allowed' };
  }
  return { ok: true, host };
}

export function validateDraft(
  draft: ServerDraft,
  takenNames: readonly string[],
  allowedHosts: readonly string[],
  allowLoopbackForTest = false
): DraftProblem[] {
  const problems: DraftProblem[] = [];
  if (!SERVER_NAME.test(draft.name)) {
    problems.push('name-invalid');
  } else if (
    takenNames.some(
      (other) => credentialRef(other, '') === credentialRef(draft.name, '')
    )
  ) {
    problems.push('name-taken');
  }

  if (draft.transport === 'stdio') {
    problems.push('stdio-unsupported');
    return problems;
  }

  if (draft.headers.some((row) => row.key.trim() === ''))
    problems.push('row-key-missing');
  if (draft.headers.some((row) => row.key.trim() === EXPRESSION_KEY))
    problems.push('row-key-reserved');

  const keyNorms = draft.headers.map((row) =>
    credentialRef('', row.key.trim())
  );
  const secretRefs = draft.headers
    .filter((row) => row.secret)
    .map(
      (row) =>
        row.secretRef ?? credentialRef(draft.name, `HEADER_${row.key.trim()}`)
    );
  if (draft.auth === 'token') {
    secretRefs.push(draft.tokenRef ?? credentialRef(draft.name, 'TOKEN'));
  }
  if (
    new Set(keyNorms).size !== keyNorms.length ||
    new Set(secretRefs).size !== secretRefs.length
  ) {
    problems.push('row-key-duplicate');
  }
  if (
    draft.headers.some(
      (row) => row.secret && row.value === '' && row.secretRef === undefined
    )
  ) {
    problems.push('row-secret-missing');
  }

  const hostCheck = isHostAllowed(
    draft.url,
    allowedHosts,
    allowLoopbackForTest
  );
  if (!hostCheck.ok) problems.push(hostCheck.problem);

  if (
    draft.auth === 'token' &&
    draft.token === '' &&
    draft.tokenRef === undefined
  ) {
    problems.push('token-missing');
  }
  if (
    draft.auth === 'oauth' &&
    SERVER_NAME.test(draft.name) &&
    !OAUTH_NAME.test(draft.name)
  ) {
    problems.push('name-oauth');
  }
  if (
    draft.auth !== 'none' &&
    draft.headers.some(
      (row) => row.key.trim().toLowerCase() === 'authorization'
    )
  ) {
    problems.push('authorization-header');
  }
  return problems;
}
