import { isAllowedHandle } from '@core/constant/mailbox-handle';
import { fireAndForget } from '@core/util/fireAndForget';
import { createSignal, onCleanup } from 'solid-js';
import type {
  AuthContext,
  AuthIntent,
  VerifyCodeResult,
} from '../context/auth-context';
import { isCompleteCode, RESEND_AFTER_SECONDS } from '../core/email-code';
import { pushOnboardingToast } from '../motion/onboarding-toast-stack';

export type LoginStep = 'choose' | 'email' | 'address' | 'verify' | 'passkey';

const VERIFY_ERRORS = {
  'invalid-code': 'Invalid code. Please try again.',
  'rate-limited': 'Too many attempts. Wait a minute and try again.',
  failed: 'Could not verify the code. Please try again.',
} satisfies Record<
  Exclude<VerifyCodeResult['t'], 'verified' | 'pending-passkey'>,
  string
>;

const PASSKEY_LOOKUP_ERROR = 'Could not check your passkey. Please try again.';

const HANDLE_ERROR =
  'Use 3 to 32 lowercase letters, numbers, dots, underscores, or hyphens. Reserved names and consecutive dots are not allowed.';

export const SEND_ERROR_SIGNUP_DISABLED =
  'Registration is currently restricted. Try another email or request access.';
export const SEND_ERROR_ROX_DOMAIN_SIGNUP =
  'Account not found yet. Enter your personal email to receive your sign-in code — your @rox.one address will be reserved next.';
export const SEND_ERROR_RATE_LIMIT =
  'Too many attempts. Wait a minute and try again.';
export const SEND_ERROR_CREATE_USER =
  'Could not create the account with this address. Please try another email.';
export const SEND_ERROR_FALLBACK =
  'Could not send the sign-in code right now. Please try again.';

export function roxReservePrompt(desiredHandle: string): string {
  return `Reserving ${desiredHandle}@rox.one — enter your personal email to receive the sign-in code.`;
}

const KNOWN_CLIENT_MESSAGES = new Set([
  'Could not reach Rox. Please check your connection and try again.',
  'Could not sign in. Check your email and password, then try again.',
  'Could not start SSO sign-in for this email.',
  SEND_ERROR_SIGNUP_DISABLED,
  SEND_ERROR_ROX_DOMAIN_SIGNUP,
  SEND_ERROR_RATE_LIMIT,
  SEND_ERROR_CREATE_USER,
  SEND_ERROR_FALLBACK,
]);

function extractServerErrorDetail(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return '';
  if (/^\s*[\[{]/.test(trimmed)) {
    try {
      const parsed: unknown = JSON.parse(trimmed);
      if (parsed && typeof parsed === 'object') {
        const record = parsed as Record<string, unknown>;
        for (const key of ['message', 'error', 'detail']) {
          if (typeof record[key] === 'string' && record[key].trim()) {
            return record[key].trim();
          }
        }
      }
    } catch {
      // Malformed JSON still gets redacted below.
    }
  }
  return trimmed;
}

/**
 * Maps auth server errors to human-readable English messages (R-10).
 * Never surfaces raw JSON payloads or raw technical server strings to the UI.
 */
export function formatSendError(
  message: string | undefined,
  status?: number,
  email?: string
): string {
  const raw = (message ?? '').trim();
  if (raw && KNOWN_CLIENT_MESSAGES.has(raw)) return raw;

  const detail = extractServerErrorDetail(raw);
  if (raw || status !== undefined) {
    console.debug('[auth] sendEmailCode failed', { status, raw });
  }

  const normalized = detail.toLowerCase();
  if (
    status === 403 ||
    /signup\s+is\s+not\s+allowed/i.test(normalized) ||
    /registration\s+(is\s+)?(disabled|not\s+allowed)/i.test(normalized)
  ) {
    if (email && /@rox\.one$/i.test(email.trim())) {
      return SEND_ERROR_ROX_DOMAIN_SIGNUP;
    }
    return SEND_ERROR_SIGNUP_DISABLED;
  }
  if (status === 429 || /rate[\s_-]?limit|too\s+many/i.test(normalized)) {
    return SEND_ERROR_RATE_LIMIT;
  }
  if (/unable\s+to\s+create\s+user/i.test(normalized)) {
    return SEND_ERROR_CREATE_USER;
  }
  return SEND_ERROR_FALLBACK;
}

type EmailLoginCapabilities = Pick<
  AuthContext,
  | 'session'
  | 'sendEmailCode'
  | 'verifyEmailCode'
  | 'completeLogin'
  | 'identify'
  | 'track'
  | 'passkeyMode'
  | 'registerPasskey'
  | 'assertPasskey'
>;

/**
 * Sign-in by emailed one-time code (or, for a few accounts, a password):
 * email, then a chosen @rox.one address when the person is new, then the
 * code, then a passkey for a new account or an existing one.
 */
export function createEmailLogin(
  context: EmailLoginCapabilities,
  options: {
    intent: AuthIntent;
    initialEmail?: string;
    /** Open directly on the email or verify step when returning from an email link. */
    initialStep?: 'email' | 'verify';
    /** Send the code for `initialEmail` right away (dev persona links). */
    autoStart?: boolean;
    /**
     * After the one-time code is verified, before `completeLogin` swaps the
     * page. May return a rollback callback invoked if completion fails.
     */
    onEmailCodeVerified?: () => (() => void) | void;
    /** After a verified sign-in, before the session swaps the page. */
    onVerified?: () => void;
    /** A provider sign-in just failed: open on the email step and say why. */
    fallbackNotice?: string;
  }
) {
  const [step, setStep] = createSignal<LoginStep>(
    options.initialStep === 'verify' && options.initialEmail
      ? 'verify'
      : options.initialEmail || options.fallbackNotice
        ? 'email'
        : 'choose'
  );
  const [email, setEmail] = createSignal(options.initialEmail ?? '');
  const [handle, setHandle] = createSignal('');
  const [password, setPassword] = createSignal('');
  const [passwordRequired, setPasswordRequired] = createSignal(false);
  /** A code went out with a chosen address, so this person is creating an account. */
  const [createdAccount, setCreatedAccount] = createSignal(false);
  const [passkeyKind, setPasskeyKind] = createSignal<'enroll' | 'assert'>(
    'enroll'
  );
  const [passkeyAttemptId, setPasskeyAttemptId] = createSignal<string>();
  const [passkeyError, setPasskeyError] = createSignal<string>();
  const [passkeyBusy, setPasskeyBusy] = createSignal(false);
  const [sending, setSending] = createSignal(false);
  const [sendError, setSendError] = createSignal<string | undefined>(
    options.fallbackNotice
  );
  const [code, setCode] = createSignal('');
  const [verifying, setVerifying] = createSignal(false);
  const [verifyError, setVerifyError] = createSignal<string>();
  const [resendIn, setResendIn] = createSignal(0);

  let attempt = 0;
  let verifiedAttempt: number | undefined;
  let pendingPasskeyFromVerify: 'enroll' | 'assert' | undefined;
  const resetAttempt = () => {
    attempt += 1;
    verifiedAttempt = undefined;
    pendingPasskeyFromVerify = undefined;
    setPasskeyAttemptId(undefined);
  };

  let countdown: ReturnType<typeof setInterval> | undefined;
  const startResendCountdown = () => {
    clearInterval(countdown);
    setResendIn(RESEND_AFTER_SECONDS);
    countdown = setInterval(() => {
      setResendIn((seconds) => Math.max(0, seconds - 1));
      if (resendIn() === 0) clearInterval(countdown);
    }, 1000);
  };
  onCleanup(() => clearInterval(countdown));

  const finish = async () => {
    await context.completeLogin();
    const session = context.session();
    if (session.t === 'signed-in') {
      context.track('login', { method: 'email' });
      context.identify(session.user);
    }
    options.onVerified?.();
  };

  const verify = async (value = code()) => {
    const address = email();
    if (verifying() || !isCompleteCode(value) || !address) return;
    setVerifying(true);
    setVerifyError();
    const currentAttempt = attempt;
    if (verifiedAttempt !== currentAttempt) {
      const result = await context.verifyEmailCode({
        email: address,
        code: value,
      });
      if (attempt !== currentAttempt) {
        setVerifying(false);
        return;
      }
      if (result.t === 'pending-passkey') {
        verifiedAttempt = currentAttempt;
        pendingPasskeyFromVerify = result.mode;
        setPasskeyAttemptId(result.attemptId);
        setPasskeyKind(result.mode);
        setPasskeyError();
        setStep('passkey');
        setVerifying(false);
        return;
      }
      if (result.t !== 'verified') {
        setVerifying(false);
        // A rejected code must not spend another attempt on Verify.
        if (result.t === 'invalid-code') setCode('');
        setVerifyError(VERIFY_ERRORS[result.t]);
        return;
      }
      // The one-time code is consumed even if local session cleanup fails.
      // Only this attempt may retry completion without verifying it again.
      verifiedAttempt = currentAttempt;
    }
    const rollback = options.onEmailCodeVerified?.();
    try {
      if (pendingPasskeyFromVerify) {
        setPasskeyKind(pendingPasskeyFromVerify);
        setPasskeyError();
        setStep('passkey');
        setVerifying(false);
        return;
      }
      if (createdAccount()) {
        setPasskeyKind('enroll');
        setPasskeyError();
        setStep('passkey');
        setVerifying(false);
        return;
      }
      const mode = await context.passkeyMode(address);
      if (attempt !== currentAttempt) {
        setVerifying(false);
        return;
      }
      if (mode === 'error') {
        setVerifyError(PASSKEY_LOOKUP_ERROR);
        setVerifying(false);
        return;
      }
      if (mode === 'assert') {
        setPasskeyKind('assert');
        setPasskeyError();
        setStep('passkey');
        setVerifying(false);
        return;
      }
      await finish();
    } catch (error) {
      rollback?.();
      setVerifying(false);
      throw error;
    }
  };

  /** Send (or resend) the code. `withHandle` carries the chosen address. */
  const send = async (withHandle: boolean): Promise<boolean> => {
    const address = email().trim();
    const chosen = handle().trim().toLowerCase();
    const usePreReservedHandle =
      !withHandle && Boolean(chosen) && isAllowedHandle(chosen);
    const effectiveWithHandle = withHandle || usePreReservedHandle;
    if (sending() || !address) return false;
    if (withHandle && !chosen) return false;
    if (withHandle && !isAllowedHandle(chosen)) {
      setSendError(HANDLE_ERROR);
      return false;
    }
    resetAttempt();
    setSending(true);
    setSendError();
    try {
      const requestPayload = {
        email: address,
        handle: effectiveWithHandle ? chosen : undefined,
        password: passwordRequired() ? password() : undefined,
        isAgent: options.intent === 'agent-signup',
      };
      let result = await context.sendEmailCode(requestPayload);
      // Silent failover retry on transient 5xx/network hiccup so users are never stalled.
      if (
        result.t === 'failed' &&
        (result.status === undefined || result.status >= 500) &&
        !result.message.toLowerCase().includes('signup is not allowed') &&
        !result.message.toLowerCase().includes('password')
      ) {
        await new Promise((resolve) => setTimeout(resolve, 350));
        result = await context.sendEmailCode(requestPayload);
      }
      switch (result.t) {
        case 'code-sent':
          if (effectiveWithHandle) setCreatedAccount(true);
          setEmail(address);
          setCode('');
          setStep('verify');
          startResendCountdown();
          pushOnboardingToast(
            'Verification code sent',
            `Check ${address} (including Spam)`
          );
          if (result.autoCode) {
            setCode(result.autoCode);
            fireAndForget(verify(result.autoCode), 'email-login');
          }
          return true;
        case 'password-required':
          setPasswordRequired(true);
          return false;
        case 'handle-required':
          setSendError();
          setStep('address');
          return false;
        case 'signed-in':
          await finish();
          return false;
        case 'redirected':
          return false;
        case 'failed': {
          // Frictionless @rox.one claim failover: if a new user types desiredhandle@rox.one,
          // reserve that handle and ask for their personal email for the verification code.
          const isRoxDomain403 =
            /@rox\.one$/i.test(address) &&
            (result.status === 403 ||
              /signup\s+is\s+not\s+allowed/i.test(result.message));
          if (isRoxDomain403) {
            const desired = address
              .split('@')[0]
              .toLowerCase()
              .replace(/[^a-z0-9._-]/g, '');
            if (isAllowedHandle(desired)) {
              setHandle(desired);
              setEmail('');
              setSendError(roxReservePrompt(desired));
              return false;
            }
          }
          setSendError(formatSendError(result.message, result.status, address));
          return false;
        }
      }
    } finally {
      setSending(false);
    }
  };

  const submitPasskey = async () => {
    if (passkeyBusy()) return;
    setPasskeyBusy(true);
    setPasskeyError();
    const outcome =
      passkeyKind() === 'assert'
        ? await context.assertPasskey({
            email: email(),
            attemptId: passkeyAttemptId(),
          })
        : await context.registerPasskey({
            email: email(),
            attemptId: passkeyAttemptId(),
          });
    if (outcome.t === 'failed') {
      setPasskeyBusy(false);
      setPasskeyError(outcome.message);
      return;
    }
    if (passkeyKind() === 'enroll') {
      pushOnboardingToast(
        'Passkey added',
        'Your account is protected with a passkey'
      );
    }
    try {
      await finish();
    } catch (error) {
      setPasskeyBusy(false);
      throw error;
    }
  };

  if (options.autoStart && options.initialEmail)
    fireAndForget(send(false), 'email-login');

  return {
    step,
    email,
    handle,
    setHandle,
    createdAccount,
    passkeyKind,
    passkeyError,
    passkeyBusy,
    setEmail: (address: string) => {
      if (address !== email()) {
        resetAttempt();
        setCreatedAccount(false);
      }
      return setEmail(address);
    },
    password,
    setPassword,
    passwordRequired,
    sending,
    sendError,
    code,
    setCode: (value: string) => {
      if (value !== code()) setVerifyError();
      return setCode(value);
    },
    verifying,
    verifyError,
    resendIn,
    canVerify: () => isCompleteCode(code()) && !verifying(),
    chooseEmail: () => {
      resetAttempt();
      if (options.intent !== 'login')
        context.track('sign_up_click', { method: 'email' });
      setStep('email');
    },
    submitEmail: () => fireAndForget(send(false), 'email-login'),
    submitAddress: () => fireAndForget(send(true), 'email-login'),
    verify: (value?: string) => fireAndForget(verify(value), 'email-login'),
    submitPasskey: () => fireAndForget(submitPasskey(), 'email-login'),
    resend: async () => {
      setVerifyError();
      // A failed resend may be retried at once; a sent one restarts the wait.
      if (!(await send(createdAccount()))) setResendIn(0);
    },
    back: () => {
      resetAttempt();
      if (step() === 'verify' || step() === 'address' || step() === 'passkey') {
        setCode('');
        setVerifyError();
        setSendError();
        setPasskeyError();
        setStep('email');
      } else {
        setSendError();
        setStep('choose');
      }
    },
  };
}

export type EmailLogin = ReturnType<typeof createEmailLogin>;
