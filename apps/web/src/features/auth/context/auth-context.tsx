import type { AppEvents } from '@app/lib/analytics/app-events';
import { type Accessor, createContext, useContext } from 'solid-js';
import type { MobileWelcomeResult } from '../core/mobile-welcome';

export type AuthUser = {
  id: string;
  email: string | undefined;
  tutorialComplete: boolean;
  isAgent: boolean;
};

export type AuthSession =
  | { t: 'loading' }
  | { t: 'signed-out' }
  | { t: 'signed-in'; user: AuthUser };

export type SsoProvider = 'google' | 'microsoft' | 'apple';
export type AuthIntent = 'login' | 'signup' | 'agent-signup';

export type SendCodeResult =
  /** `autoCode`: local backends return the code so dev logins are one click. */
  | { t: 'code-sent'; autoCode?: string }
  /** This address signs in with a password; ask for it and send again. */
  | { t: 'password-required' }
  /** The address is new and a handle is needed to create its account. */
  | { t: 'handle-required' }
  /** A password login finished without a code. */
  | { t: 'signed-in' }
  /** The address belongs to an SSO domain; the page is navigating there. */
  | { t: 'redirected' }
  | { t: 'failed'; message: string; status?: number };

export type VerifyCodeResult =
  | { t: 'verified' }
  /** OTP proved the email, but a passkey ceremony is required before session tokens are issued. */
  | { t: 'pending-passkey'; mode: 'enroll' | 'assert'; attemptId?: string }
  | { t: 'invalid-code' }
  /** Too many attempts for this address; the code itself may be right. */
  | { t: 'rate-limited' }
  | { t: 'failed' };

/** Whether this email already has a passkey, or `'error'` when lookup failed (fail closed). */
export type PasskeyLookup = 'assert' | 'none' | 'error';

export type PasskeyResult =
  | { t: 'registered' }
  | { t: 'asserted' }
  | { t: 'failed'; message: string };

type AuthEventName =
  | 'login'
  | 'sign_up_click'
  | 'mobile_web_welcome_viewed'
  | 'mobile_web_signup_sent_viewed'
  | 'login_from_onboarding';
type TrackAuth = <E extends AuthEventName>(
  event: E,
  data?: E extends keyof AppEvents ? AppEvents[E] : Record<string, unknown>
) => void;

/** Everything sign-in and sign-up need from the app. */
export type AuthContext = {
  session: Accessor<AuthSession>;
  /** Leaves for the identity provider; on web the page navigates away. */
  startSso(provider: SsoProvider, intent: AuthIntent): Promise<void>;
  sendEmailCode(input: {
    email: string;
    /** Required when this address creates a new account. */
    handle?: string;
    password?: string;
    isAgent: boolean;
  }): Promise<SendCodeResult>;
  verifyEmailCode(input: {
    email: string;
    code: string;
  }): Promise<VerifyCodeResult>;
  /** `assert` when a passkey is already stored for this email. */
  passkeyMode(email: string): Promise<PasskeyLookup>;
  /** Creates a passkey from a server challenge. A failure does not sign the person in. */
  registerPasskey(input: {
    email: string;
    attemptId?: string;
  }): Promise<PasskeyResult>;
  /** Uses the passkey already stored for this email. */
  assertPasskey(input: {
    email: string;
    attemptId?: string;
  }): Promise<PasskeyResult>;
  /** Exchanges the auth service's return-URL code for session cookies. */
  redeemSessionToken(token: string): Promise<boolean>;
  /** Refreshes everything that depends on who is signed in. */
  completeLogin(): Promise<void>;
  sendMobileWelcomeEmail(email: string): Promise<MobileWelcomeResult>;
  identify(user: {
    id: string;
    email: string | undefined;
    /** Person properties set once. Mobile capture uses this for attribution. */
    setOnce?: Record<string, string>;
  }): void;
  /** Ad conversions for a mobile-web lead, deduplicated by email. */
  trackMobileSignupLead(email: string): void;
  pageView(name: AuthIntent): void;
  track: TrackAuth;
  notifyFailure(message: string): void;
};

const Context = createContext<AuthContext>();

export const AuthProvider = Context.Provider;

export function useAuthContext(): AuthContext {
  const context = useContext(Context);
  if (!context) throw new Error('AuthProvider is required');
  return context;
}
