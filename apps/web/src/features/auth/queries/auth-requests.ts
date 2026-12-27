import {
  appendMetaClickIds,
  metaClickHeaders,
} from '@app/lib/analytics/metaClickIds';
import { SERVER_HOSTS } from '@core/constant/servers';
import { platformFetch } from '@core/util/platformFetch';
import { authServiceClient } from '@service-auth/client';
import type {
  PasskeyLookup,
  PasskeyResult,
  SendCodeResult,
  VerifyCodeResult,
} from '../context/auth-context';

/** Where the passwordless magic link returns. */
const REDIRECT_URI = `${window.location.origin}/app`;

/** The one account that signs in with a password instead of a code. */
const PASSWORD_LOGIN_EMAIL_SHA256 =
  '0d10222b5594dbb0eb5d2bccbc9b5d8e9ff83e99421b573fb32c8a7b74491c81';

async function isPasswordLogin(email: string) {
  const digest = await crypto.subtle.digest(
    'SHA-256',
    new TextEncoder().encode(email.toLowerCase())
  );
  const hex = Array.from(new Uint8Array(digest))
    .map((byte) => byte.toString(16).padStart(2, '0'))
    .join('');
  return hex === PASSWORD_LOGIN_EMAIL_SHA256;
}

const referralCode = () =>
  new URL(window.location.href).searchParams.get('referral_code');

/** The service's 400 for an unknown address sent without a signup handle. */
const HANDLE_REQUIRED = 'handle is required';

/** Starts passwordless sign-in, or signs in a password account directly. */
export async function sendEmailCode(input: {
  email: string;
  handle?: string;
  password?: string;
  isAgent: boolean;
}): Promise<SendCodeResult> {
  const { email, handle, password, isAgent } = input;
  if (await isPasswordLogin(email)) {
    if (!password) return { t: 'password-required' };
    const tokens = await authServiceClient.passwordLogin({ password, email });
    return tokens.isErr()
      ? {
          t: 'failed',
          message:
            'Could not sign in. Check your email and password, then try again.',
        }
      : { t: 'signed-in' };
  }

  const referral_code = referralCode();
  const response = await platformFetch(
    `${SERVER_HOSTS['auth-service']}/login/passwordless`,
    {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        ...metaClickHeaders(),
      },
      body: JSON.stringify({
        redirect_uri: REDIRECT_URI,
        email,
        ...(handle && { handle }),
        ...(referral_code && { referral_code }),
        ...(isAgent && { is_agent: true }),
      }),
    }
  ).catch(() => undefined);
  if (!response)
    return {
      t: 'failed',
      message:
        'Could not reach Rox. Please check your connection and try again.',
    };
  if (!response.ok) {
    const message = await response.text();
    // An unknown address needs a handle; the form asks for one and resends.
    if (
      response.status === 400 &&
      message.trim().toLowerCase().includes(HANDLE_REQUIRED)
    )
      return { t: 'handle-required' };
    return { t: 'failed', message, status: response.status };
  }

  // 202: the address must sign in through its organization's identity provider.
  if (response.status === 202) {
    const body: unknown = await response.json().catch(() => undefined);
    if (
      !body ||
      typeof body !== 'object' ||
      !('idp_id' in body) ||
      typeof body.idp_id !== 'string' ||
      !body.idp_id
    )
      return {
        t: 'failed',
        message: 'Could not start SSO sign-in for this email.',
      };
    const sso = new URL(`${SERVER_HOSTS['auth-service']}/login/sso`);
    sso.searchParams.set('idp_id', body.idp_id);
    sso.searchParams.set('login_hint', email);
    if (referral_code) sso.searchParams.set('referral_code', referral_code);
    appendMetaClickIds(sso);
    window.location.href = sso.toString();
    return { t: 'redirected' };
  }

  // Local backends return the code so seeded persona logins skip the inbox.
  if (import.meta.env.DEV) {
    const body = (await response.json().catch(() => undefined)) as
      | { code?: string }
      | undefined;
    if (body?.code) return { t: 'code-sent', autoCode: body.code };
  }
  return { t: 'code-sent' };
}

export async function verifyEmailCode(input: {
  email: string;
  code: string;
}): Promise<VerifyCodeResult> {
  const response = await platformFetch(
    `${SERVER_HOSTS['auth-service']}/oauth/passwordless/${encodeURIComponent(input.code)}?email=${encodeURIComponent(input.email)}&disable_redirect=true`,
    { cache: 'no-store', credentials: 'include' }
  ).catch(() => undefined);
  if (!response) return { t: 'failed' };
  if (response.status === 401) return { t: 'invalid-code' };
  if (response.status === 429) return { t: 'rate-limited' };
  if (!response.ok) return { t: 'failed' };

  const body = (await response.json().catch(() => undefined)) as
    | {
        pending_passkey?: boolean;
        registration_session?: boolean;
        passkey_mode?: string;
        attempt_id?: string;
      }
    | undefined;

  if (body?.pending_passkey || body?.registration_session) {
    return {
      t: 'pending-passkey',
      mode: body.passkey_mode === 'assert' ? 'assert' : 'enroll',
      attemptId:
        typeof body.attempt_id === 'string' ? body.attempt_id : undefined,
    };
  }

  return { t: 'verified' };
}

const PASSKEY_BROWSER = 'This browser does not support passkeys.';
const PASSKEY_MISSING = 'No passkey was created.';
const PASSKEY_UNREACHABLE =
  'Could not reach Rox. Please check your connection and try again.';

function passkeyBrowserErrorName(error: unknown): string {
  const name = error instanceof DOMException ? error.name : undefined;
  switch (name) {
    case 'AbortError':
    case 'ConstraintError':
    case 'InvalidStateError':
    case 'NotAllowedError':
    case 'NotSupportedError':
    case 'SecurityError':
      return name;
    default:
      return 'UnknownError';
  }
}

/**
 * Maps raw passkey endpoint responses into calm, actionable English copy so
 * low-level strings like "rate limit exceeded" never appear directly in the UI.
 */
export function formatPasskeyError(raw: string, status?: number): string {
  const normalized = raw.trim().toLowerCase();
  if (status === 429 || /rate[\s_-]?limit|too\s+many/i.test(normalized)) {
    return 'Too many attempts right now. Please wait a moment and try again.';
  }
  if (
    status === 401 ||
    /registration session expired|session expired|session required/i.test(
      normalized
    )
  ) {
    return 'Your sign-in session expired. Go back to request a fresh code.';
  }
  if (/challenge expired|challenge mismatch/i.test(normalized)) {
    return 'The verification prompt expired. Tap the button to try again.';
  }
  if (/credential already registered/i.test(normalized)) {
    return 'This passkey is already saved to your account.';
  }
  if (/origin mismatch|rpidhash mismatch/i.test(normalized)) {
    return 'Passkey domain mismatch. Reload the page and try again.';
  }
  if (/account is inactive/i.test(normalized)) {
    return 'This account is currently inactive.';
  }
  return 'Could not complete passkey verification. Please try again.';
}

function bytesFromBase64Url(value: string): Uint8Array<ArrayBuffer> {
  const padded = value.replace(/-/g, '+').replace(/_/g, '/');
  const pad =
    padded.length % 4 === 0
      ? padded
      : padded + '='.repeat(4 - (padded.length % 4));
  const binary = atob(pad);
  const bytes = new Uint8Array(new ArrayBuffer(binary.length));
  for (let index = 0; index < binary.length; index += 1)
    bytes[index] = binary.charCodeAt(index);
  return bytes;
}

function base64UrlFromBytes(bytes: Uint8Array): string {
  let binary = '';
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary)
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/g, '');
}

async function postPasskey(
  path: string,
  body: Record<string, string>,
  signal?: AbortSignal
): Promise<{ ok: true } | { ok: false; message: string }> {
  const response = await platformFetch(
    `${SERVER_HOSTS['auth-service']}${path}`,
    {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
      signal,
    }
  ).catch(() => undefined);
  if (!response) return { ok: false, message: PASSKEY_UNREACHABLE };
  if (!response.ok) {
    const message = await response.text();
    return {
      ok: false,
      message: formatPasskeyError(message, response.status),
    };
  }
  return { ok: true };
}

async function issuedChallenge(
  email: string,
  ceremony: 'register' | 'assert',
  attemptId?: string,
  signal?: AbortSignal
): Promise<
  | {
      challenge: Uint8Array<ArrayBuffer>;
      attemptId?: string;
      rpId?: string;
      allowCredentials: Uint8Array<ArrayBuffer>[];
    }
  | { message: string }
> {
  const fetchChallenge = () =>
    platformFetch(
      `${SERVER_HOSTS['auth-service']}/login/passwordless/passkey/challenge`,
      {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          email,
          ceremony,
          ...(attemptId && { attempt_id: attemptId }),
        }),
        signal,
      }
    ).catch(() => undefined);

  let response = await fetchChallenge();
  if (!signal?.aborted && (!response || response.status >= 500)) {
    await new Promise<void>((resolve) => setTimeout(resolve, 300));
    if (!signal?.aborted) response = await fetchChallenge();
  }
  if (!response) return { message: PASSKEY_UNREACHABLE };
  if (!response.ok) {
    const message = await response.text();
    return { message: formatPasskeyError(message, response.status) };
  }
  const body = (await response.json().catch(() => undefined)) as
    | {
        challenge?: string;
        attempt_id?: string;
        rp_id?: string;
        allow_credentials?: string[];
      }
    | undefined;
  if (!body?.challenge) return { message: PASSKEY_UNREACHABLE };
  const allowCredentials = Array.isArray(body.allow_credentials)
    ? body.allow_credentials
        .filter((id): id is string => typeof id === 'string' && id.length > 0)
        .map(bytesFromBase64Url)
    : [];
  return {
    challenge: bytesFromBase64Url(body.challenge),
    attemptId:
      typeof body.attempt_id === 'string' ? body.attempt_id : attemptId,
    rpId: typeof body.rp_id === 'string' ? body.rp_id : undefined,
    allowCredentials,
  };
}

/** Looks up a stored passkey. Fails closed with `'error'` on network or server errors. */
export async function passkeyMode(email: string): Promise<PasskeyLookup> {
  const response = await platformFetch(
    `${SERVER_HOSTS['auth-service']}/login/passwordless/passkey/lookup`,
    {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email }),
    }
  ).catch(() => undefined);
  if (!response?.ok) return 'error';
  const body = (await response.json().catch(() => undefined)) as
    | { stored?: boolean }
    | undefined;
  if (typeof body?.stored !== 'boolean') return 'error';
  return body.stored ? 'assert' : 'none';
}

/** Creates a passkey with a server challenge and stores the verified attestation. */
export async function registerPasskey(input: {
  email: string;
  attemptId?: string;
  label?: string;
  signal?: AbortSignal;
}): Promise<PasskeyResult> {
  if (!navigator.credentials?.create)
    return { t: 'failed', message: PASSKEY_BROWSER };
  const issued = await issuedChallenge(
    input.email,
    'register',
    input.attemptId,
    input.signal
  );
  if ('message' in issued) return { t: 'failed', message: issued.message };
  if (input.signal?.aborted) return { t: 'failed', message: PASSKEY_MISSING };
  let credential: Credential | null;
  try {
    const userId = new Uint8Array(
      await crypto.subtle.digest(
        'SHA-256',
        new TextEncoder().encode(input.email)
      )
    );
    credential = await navigator.credentials.create({
      signal: input.signal,
      publicKey: {
        challenge: issued.challenge,
        rp: { name: 'Rox', id: issued.rpId ?? window.location.hostname },
        user: {
          id: userId,
          name: input.email,
          displayName: input.email,
        },
        pubKeyCredParams: [
          { type: 'public-key', alg: -7 },
          { type: 'public-key', alg: -257 },
        ],
        authenticatorSelection: {
          residentKey: 'preferred',
          userVerification: 'preferred',
        },
        timeout: 60_000,
      },
    });
  } catch (error) {
    // Do not log browser messages, challenges, or credential identifiers.
    console.warn(
      '[Rox Passkey] Browser registration failed:',
      passkeyBrowserErrorName(error)
    );
    return { t: 'failed', message: PASSKEY_MISSING };
  }
  if (input.signal?.aborted || !credential || credential.type !== 'public-key')
    return { t: 'failed', message: PASSKEY_MISSING };
  const created = credential as PublicKeyCredential;
  const attestation = created.response as AuthenticatorAttestationResponse;
  if (!attestation.attestationObject)
    return { t: 'failed', message: PASSKEY_MISSING };
  const stored = await postPasskey(
    '/login/passwordless/passkey',
    {
      email: input.email,
      credential_id: created.id,
      client_data_json: base64UrlFromBytes(
        new Uint8Array(attestation.clientDataJSON)
      ),
      attestation_object: base64UrlFromBytes(
        new Uint8Array(attestation.attestationObject)
      ),
      ...(issued.attemptId && { attempt_id: issued.attemptId }),
      ...(input.label && { label: input.label }),
    },
    input.signal
  );
  return stored.ok
    ? { t: 'registered' }
    : { t: 'failed', message: stored.message };
}

/** Uses the passkey already stored for this email and sends cryptographic assertion proofs. */
export async function assertPasskey(input: {
  email: string;
  attemptId?: string;
}): Promise<PasskeyResult> {
  if (!navigator.credentials?.get)
    return { t: 'failed', message: PASSKEY_BROWSER };
  const issued = await issuedChallenge(input.email, 'assert', input.attemptId);
  if ('message' in issued) return { t: 'failed', message: issued.message };
  let credential: Credential | null;
  try {
    credential = await navigator.credentials.get({
      publicKey: {
        challenge: issued.challenge,
        ...(issued.rpId && { rpId: issued.rpId }),
        ...(issued.allowCredentials.length > 0 && {
          allowCredentials: issued.allowCredentials.map((id) => ({
            type: 'public-key' as const,
            id,
          })),
        }),
        userVerification: 'preferred',
        timeout: 60_000,
      },
    });
  } catch {
    return { t: 'failed', message: PASSKEY_MISSING };
  }
  if (!credential || credential.type !== 'public-key')
    return { t: 'failed', message: PASSKEY_MISSING };
  const asserted = credential as PublicKeyCredential;
  const assertion = asserted.response as AuthenticatorAssertionResponse;
  if (!assertion.authenticatorData || !assertion.signature)
    return { t: 'failed', message: PASSKEY_MISSING };
  const stored = await postPasskey('/login/passwordless/passkey/assert', {
    email: input.email,
    credential_id: asserted.id,
    client_data_json: base64UrlFromBytes(
      new Uint8Array(assertion.clientDataJSON)
    ),
    authenticator_data: base64UrlFromBytes(
      new Uint8Array(assertion.authenticatorData)
    ),
    signature: base64UrlFromBytes(new Uint8Array(assertion.signature)),
    ...(issued.attemptId && { attempt_id: issued.attemptId }),
  });
  return stored.ok
    ? { t: 'asserted' }
    : { t: 'failed', message: stored.message };
}

/** Exchanges the session code an SSO return carries for session cookies. */
export async function exchangeSessionCode(token: string): Promise<boolean> {
  const result = await authServiceClient.sessionLogin({ session_code: token });
  if (result.isErr())
    console.error('Failed to redeem session code', result.error);
  return result.isOk();
}
