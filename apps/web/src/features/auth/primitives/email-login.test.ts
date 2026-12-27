import { createRoot } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import type {
  AuthSession,
  PasskeyLookup,
  VerifyCodeResult,
} from '../context/auth-context';
import { formatPasskeyError } from '../queries/auth-requests';
import {
  createEmailLogin,
  formatSendError,
  roxReservePrompt,
  SEND_ERROR_CREATE_USER,
  SEND_ERROR_FALLBACK,
  SEND_ERROR_RATE_LIMIT,
  SEND_ERROR_ROX_DOMAIN_SIGNUP,
  SEND_ERROR_SIGNUP_DISABLED,
} from './email-login';

const pending = vi.hoisted(() => [] as Promise<void>[]);
vi.mock('@core/util/fireAndForget', () => ({
  fireAndForget(work: Promise<void>) {
    pending.push(work);
    work.catch(() => {});
  },
}));
afterEach(() => {
  pending.length = 0;
});

function setup() {
  const failure = new Error('Contact cleanup failed');
  const completeLogin = vi.fn(async () => {}).mockRejectedValueOnce(failure);
  const verified = vi.fn();
  const context = {
    session: (): AuthSession => ({ t: 'signed-out' }),
    sendEmailCode: vi.fn(async () => ({ t: 'code-sent' as const })),
    // The server consumes a successful code before local cleanup runs.
    verifyEmailCode: vi
      .fn<() => Promise<VerifyCodeResult>>()
      .mockResolvedValueOnce({ t: 'verified' })
      .mockResolvedValue({ t: 'invalid-code' }),
    completeLogin,
    identify: vi.fn(),
    track: vi.fn(),
    passkeyMode: vi.fn<(email: string) => Promise<PasskeyLookup>>(
      async () => 'none'
    ),
    registerPasskey: vi.fn(async () => ({ t: 'registered' as const })),
    assertPasskey: vi.fn(async () => ({ t: 'asserted' as const })),
  };
  const owner = createRoot((dispose) => ({
    login: createEmailLogin(context, {
      intent: 'login',
      initialEmail: 'user@example.com',
      onVerified: verified,
    }),
    dispose,
  }));
  return { ...owner, context, failure, completeLogin, verified };
}

it('sends a mixed-case address in lowercase and returns from the passkey step', async () => {
  const { login, dispose, context, completeLogin } = setup();
  try {
    login.setHandle('Ada');
    login.submitAddress();
    await pending.at(-1);
    expect(context.sendEmailCode).toHaveBeenCalledWith(
      expect.objectContaining({ handle: 'ada' })
    );
    expect(login.createdAccount()).toBe(true);
    login.setCode('424242');
    login.verify();
    await pending.at(-1);
    expect(login.step()).toBe('passkey');
    login.back();
    expect(login.step()).toBe('email');
    expect(login.createdAccount()).toBe(true);
    expect(completeLogin).not.toHaveBeenCalled();
  } finally {
    dispose();
  }
});

it('retries local completion without resubmitting a consumed code', async () => {
  const { login, dispose, context, failure, completeLogin, verified } = setup();
  try {
    login.setCode('424242');
    login.verify();
    expect(login.verifying()).toBe(true);
    await expect(pending.at(-1)).rejects.toBe(failure);
    expect(login.verifying()).toBe(false);
    expect(login.canVerify()).toBe(true);
    expect(verified).not.toHaveBeenCalled();
    // Repeating the same input does not start a different login attempt.
    login.setEmail('user@example.com');
    login.verify();
    await pending.at(-1);
    expect(context.verifyEmailCode).toHaveBeenCalledOnce();
    expect(completeLogin).toHaveBeenCalledTimes(2);
    expect(verified).toHaveBeenCalledOnce();
    expect(login.verifying()).toBe(true);
  } finally {
    dispose();
  }
});

it.each(['address', 'back', 'resend', 'send', 'choose'] as const)(
  'requires a fresh server verification after %s starts another attempt',
  async (action) => {
    const { login, dispose, context, failure, completeLogin, verified } =
      setup();
    try {
      login.submitEmail();
      await pending.at(-1);
      login.setCode('424242');
      login.verify();
      await expect(pending.at(-1)).rejects.toBe(failure);
      switch (action) {
        case 'address':
          login.setEmail('other@example.com');
          break;
        case 'back':
          login.back();
          break;
        case 'resend':
          await login.resend();
          break;
        case 'send':
          login.submitEmail();
          await pending.at(-1);
          break;
        case 'choose':
          login.chooseEmail();
          break;
      }
      login.setCode('424242');
      login.verify();
      await pending.at(-1);
      expect(context.verifyEmailCode).toHaveBeenCalledTimes(2);
      expect(login.verifyError()).toBe('Invalid code. Please try again.');
      expect(login.verifying()).toBe(false);
      expect(completeLogin).toHaveBeenCalledOnce();
      expect(verified).not.toHaveBeenCalled();
    } finally {
      dispose();
    }
  }
);

it('does not carry late verification into a replacement attempt', async () => {
  const { login, dispose, context, completeLogin, verified } = setup();
  const result = Promise.withResolvers<VerifyCodeResult>();
  context.verifyEmailCode
    .mockReset()
    .mockImplementationOnce(() => result.promise)
    .mockResolvedValue({ t: 'invalid-code' });
  try {
    login.setCode('424242');
    login.verify();
    const oldVerification = pending.at(-1);
    login.back();
    login.setEmail('other@example.com');
    result.resolve({ t: 'verified' });
    await oldVerification;
    expect(completeLogin).not.toHaveBeenCalled();
    expect(verified).not.toHaveBeenCalled();
    login.setCode('424242');
    login.verify();
    await pending.at(-1);
    expect(context.verifyEmailCode).toHaveBeenCalledTimes(2);
    expect(login.verifyError()).toBe('Invalid code. Please try again.');
    expect(completeLogin).not.toHaveBeenCalled();
  } finally {
    dispose();
  }
});

it('fails closed when passkeyMode returns error instead of bypassing passkey', async () => {
  const { login, dispose, context, completeLogin, verified } = setup();
  context.passkeyMode.mockResolvedValue('error');
  try {
    login.setCode('424242');
    login.verify();
    await pending.at(-1);
    expect(login.verifyError()).toBe(
      'Could not check your passkey. Please try again.'
    );
    expect(login.verifying()).toBe(false);
    expect(completeLogin).not.toHaveBeenCalled();
    expect(verified).not.toHaveBeenCalled();
  } finally {
    dispose();
  }
});

it('holds session completion on pending-passkey and forwards attemptId to passkey ceremony', async () => {
  const { login, dispose, context, completeLogin, verified } = setup();
  completeLogin.mockReset().mockResolvedValue(undefined);
  context.verifyEmailCode.mockReset().mockResolvedValueOnce({
    t: 'pending-passkey',
    mode: 'assert',
    attemptId: 'attempt-123',
  });
  try {
    login.setCode('424242');
    login.verify();
    await pending.at(-1);
    expect(login.step()).toBe('passkey');
    expect(login.passkeyKind()).toBe('assert');
    expect(completeLogin).not.toHaveBeenCalled();
    expect(verified).not.toHaveBeenCalled();

    login.submitPasskey();
    await pending.at(-1);
    expect(context.assertPasskey).toHaveBeenCalledWith({
      email: 'user@example.com',
      attemptId: 'attempt-123',
    });
    expect(completeLogin).toHaveBeenCalledOnce();
    expect(verified).toHaveBeenCalledOnce();
  } finally {
    dispose();
  }
});

it('maps auth error payloads to human-readable English on the start screen without leaking raw JSON (R-10)', () => {
  const debugSpy = vi.spyOn(console, 'debug').mockImplementation(() => {});
  try {
    expect(formatSendError('{"message":"signup is not allowed"}', 403)).toBe(
      SEND_ERROR_SIGNUP_DISABLED
    );
    expect(
      formatSendError('{"message":"signup is not allowed"}', 403, 'gg@rox.one')
    ).toBe(SEND_ERROR_ROX_DOMAIN_SIGNUP);
    expect(formatSendError('signup is not allowed')).toBe(
      SEND_ERROR_SIGNUP_DISABLED
    );
    expect(formatSendError('{"error":"rate_limit_exceeded"}', 429)).toBe(
      SEND_ERROR_RATE_LIMIT
    );
    expect(formatSendError('unable to create user', 500)).toBe(
      SEND_ERROR_CREATE_USER
    );
    const unknown = formatSendError('{"message":"pg error: dup key"}', 500);
    expect(unknown).toBe(SEND_ERROR_FALLBACK);
    expect(unknown).not.toContain('{');
    expect(unknown).not.toContain('pg error');
    expect(roxReservePrompt('alex')).toContain('alex@rox.one');
  } finally {
    debugSpy.mockRestore();
  }
});

it('humanizes raw passkey error payloads without leaking rate limit internals', () => {
  const rateLimitMsg = formatPasskeyError('rate limit exceeded', 429);
  expect(rateLimitMsg).toBe(
    'Too many attempts right now. Please wait a moment and try again.'
  );
  expect(rateLimitMsg).not.toBe('rate limit exceeded');

  expect(formatPasskeyError('registration session expired', 401)).toBe(
    'Your sign-in session expired. Go back to request a fresh code.'
  );
  expect(formatPasskeyError('challenge expired', 400)).toBe(
    'The verification prompt expired. Tap the button to try again.'
  );
  expect(formatPasskeyError('{"error":"unexpected db failure"}', 500)).toBe(
    'Could not complete passkey verification. Please try again.'
  );
});

it('runs onEmailCodeVerified after code verification and before completeLogin', async () => {
  const order: string[] = [];
  const context = {
    session: (): AuthSession => ({ t: 'signed-out' }),
    sendEmailCode: vi.fn(async () => ({ t: 'code-sent' as const })),
    verifyEmailCode: vi.fn(async (): Promise<VerifyCodeResult> => {
      order.push('verifyEmailCode');
      return { t: 'verified' };
    }),
    completeLogin: vi.fn(async () => {
      order.push('completeLogin');
    }),
    identify: vi.fn(),
    track: vi.fn(),
    passkeyMode: vi.fn(async (): Promise<PasskeyLookup> => 'none'),
    registerPasskey: vi.fn(async () => ({ t: 'registered' as const })),
    assertPasskey: vi.fn(async () => ({ t: 'asserted' as const })),
  };
  const owner = createRoot((dispose) => ({
    login: createEmailLogin(context, {
      intent: 'login',
      initialEmail: 'user@example.org',
      onEmailCodeVerified: () => {
        order.push('onEmailCodeVerified');
      },
      onVerified: () => {
        order.push('onVerified');
      },
    }),
    dispose,
  }));
  try {
    owner.login.setCode('424242');
    owner.login.verify();
    await pending.at(-1);
    expect(order).toEqual([
      'verifyEmailCode',
      'onEmailCodeVerified',
      'completeLogin',
      'onVerified',
    ]);
  } finally {
    owner.dispose();
  }
});

it('rolls back onEmailCodeVerified when completeLogin fails and re-applies on retry', async () => {
  const failure = new Error('session refresh failed');
  const rollback = vi.fn();
  const onEmailCodeVerified = vi.fn(() => rollback);
  const completeLogin = vi
    .fn(async () => {})
    .mockRejectedValueOnce(failure)
    .mockResolvedValueOnce(undefined);
  const context = {
    session: (): AuthSession => ({ t: 'signed-out' }),
    sendEmailCode: vi.fn(async () => ({ t: 'code-sent' as const })),
    verifyEmailCode: vi.fn(
      async (): Promise<VerifyCodeResult> => ({ t: 'verified' })
    ),
    completeLogin,
    identify: vi.fn(),
    track: vi.fn(),
    passkeyMode: vi.fn(async (): Promise<PasskeyLookup> => 'none'),
    registerPasskey: vi.fn(async () => ({ t: 'registered' as const })),
    assertPasskey: vi.fn(async () => ({ t: 'asserted' as const })),
  };
  const owner = createRoot((dispose) => ({
    login: createEmailLogin(context, {
      intent: 'login',
      initialEmail: 'user@example.org',
      onEmailCodeVerified,
    }),
    dispose,
  }));
  try {
    owner.login.setCode('424242');
    owner.login.verify();
    await expect(pending.at(-1)).rejects.toBe(failure);
    expect(onEmailCodeVerified).toHaveBeenCalledTimes(1);
    expect(rollback).toHaveBeenCalledTimes(1);

    owner.login.verify();
    await pending.at(-1);
    expect(onEmailCodeVerified).toHaveBeenCalledTimes(2);
    expect(rollback).toHaveBeenCalledTimes(1);
  } finally {
    owner.dispose();
  }
});
