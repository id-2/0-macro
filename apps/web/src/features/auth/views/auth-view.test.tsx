import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, screen, waitFor } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AuthIntent } from '../context/auth-context';
import type { FakeAuthWorld } from '../tests/fake-auth-context';
import { renderWithFakeAuth } from '../tests/render';
import { AuthView, type SignupJourneySlots } from './auth-view';

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function setup(
  options: {
    intent?: AuthIntent;
    world?: Partial<FakeAuthWorld>;
    initialEmail?: string;
    initialStep?: 'email' | 'verify';
    autoStart?: boolean;
    token?: string;
    ssoFallbackNotice?: string;
    showApple?: boolean;
    signupJourney?: (slots: SignupJourneySlots) => ReturnType<typeof Journey>;
  } = {}
) {
  const verified = vi.fn();
  const signIn = vi.fn();
  const { fake } = renderWithFakeAuth(
    () => (
      <AuthView
        intent={options.intent ?? 'login'}
        showApple={options.showApple ?? false}
        compact={false}
        initialEmail={options.initialEmail}
        initialStep={options.initialStep}
        autoStart={options.autoStart}
        token={options.token}
        ssoFallbackNotice={options.ssoFallbackNotice}
        onVerified={verified}
        onSignIn={signIn}
        signupJourney={options.signupJourney}
        signedIn={(user) => (
          <p data-testid="signed-in">
            {user().email} {user().tutorialComplete ? 'returning' : 'new'}
          </p>
        )}
      />
    ),
    options.world
  );
  return { fake, verified, signIn };
}

/** As `setup`, but the session code can arrive after the view has mounted. */
function setupWithTokenSignal(
  options: {
    world?: Partial<FakeAuthWorld>;
    /** Replaces the fake backend's redemption, e.g. to make it reject. */
    redeem?: (token: string) => Promise<boolean>;
  } = {}
) {
  const [token, setToken] = createSignal<string | undefined>(undefined);
  const { fake } = renderWithFakeAuth(
    () => (
      <AuthView
        intent="login"
        showApple={false}
        compact={false}
        token={token()}
        signedIn={(user) => (
          <p data-testid="signed-in">
            {user().email} {user().tutorialComplete ? 'returning' : 'new'}
          </p>
        )}
      />
    ),
    options.world
  );
  // Safe after render: the effect's first run sees no code and returns early,
  // so nothing redeems until setToken.
  if (options.redeem) fake.context.redeemSessionToken = options.redeem;
  return { fake, setToken };
}

const click = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole('button', { name }));
// Stepper swaps steps on the next frame, so each step is awaited.
const typeEmail = async (value: string) => {
  fireEvent.input(await screen.findByPlaceholderText('name@company.com'), {
    target: { value },
  });
  const handle = screen.queryByPlaceholderText('your-name');
  if (handle) fireEvent.input(handle, { target: { value: 'ada' } });
};
const typeCode = async (value: string) =>
  fireEvent.input(await screen.findByLabelText(/one-time code/i), {
    target: { value },
  });

describe('agent signup', () => {
  it('asks for an agent account by email', async () => {
    const { fake } = setup({ intent: 'agent-signup' });

    click('Continue with email');
    await typeEmail('agent@signup.test');
    click('Continue');
    await screen.findByText('agent@signup.test');

    expect(fake.calls()).toContain('sendAgentCode:agent@signup.test');
  });

  it('asks for an agent account through Apple', async () => {
    const { fake } = setup({ intent: 'agent-signup', showApple: true });

    click('Continue with Apple');

    await waitFor(() =>
      expect(fake.calls()).toContain('sso:apple:agent-signup')
    );
  });
});

describe('email sign-in', () => {
  it('updates a signed-in viewer without remounting their workspace on session refresh', () => {
    const { fake } = setup({
      world: {
        user: {
          id: 'macro|member@acme.com',
          email: 'member@acme.com',
          tutorialComplete: false,
          isAgent: false,
        },
      },
    });
    const workspace = screen.getByTestId('signed-in');

    fake.update((draft) => {
      if (draft.user) draft.user.tutorialComplete = true;
    });

    expect(screen.getByTestId('signed-in')).toBe(workspace);
    expect(workspace.textContent).toBe('member@acme.com returning');

    fake.update((draft) => {
      draft.user = {
        id: 'macro|another@acme.com',
        email: 'another@acme.com',
        tutorialComplete: false,
        isAgent: false,
      };
    });
    expect(screen.getByTestId('signed-in')).not.toBe(workspace);
    expect(screen.getByTestId('signed-in').textContent).toBe(
      'another@acme.com new'
    );
  });

  it('sends a code, verifies it, and hands off to the signed-in view', async () => {
    const { fake, verified } = setup();
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    await screen.findByText('returning@example.com');
    await typeCode('919513');
    await screen.findByTestId('signed-in');
    expect(screen.getByTestId('signed-in').textContent).toBe(
      'returning@example.com returning'
    );
    expect(fake.calls()).toEqual(
      expect.arrayContaining([
        'pageView:login',
        'sendCode:returning@example.com',
        'verify:returning@example.com:919513',
        'completeLogin',
        'identify:macro|returning@example.com',
      ])
    );
    expect(fake.events()).toContainEqual({
      event: 'login',
      data: { method: 'email' },
    });
    expect(verified).toHaveBeenCalledOnce();
  });

  it('asks a new person for an address, then a code, then a passkey', async () => {
    const { fake } = setup({
      world: { unknownNeedsHandle: true },
    });
    click('Continue with email');
    await typeEmail('new@person.test');
    click('Continue');
    const name = await screen.findByPlaceholderText('your-name');
    fireEvent.input(name, { target: { value: 'Ada' } });
    expect(screen.getByText('ada@rox.one')).toBeTruthy();
    click('Use this address');
    await typeCode('919513');
    await screen.findByRole('button', { name: 'Add passkey' });
    const passkeyBackBtn = screen.getByRole('button', { name: 'Back' });
    expect(passkeyBackBtn.className).toContain('border-0');
    expect(passkeyBackBtn.className).toContain('bg-transparent');
    expect(document.body.textContent ?? '').not.toMatch(/[А-Яа-яЁё]/);
    click('Add passkey');
    await screen.findByTestId('signed-in');
    expect(screen.getByTestId('signed-in').textContent).toBe(
      'new@person.test new'
    );
    expect(fake.world.chosenHandles['new@person.test']).toBe('ada');
    expect(fake.world.passkeys['new@person.test']).toBe(
      'passkey:new@person.test'
    );
    expect(screen.queryByPlaceholderText('your-name')).toBeNull();
  });

  it('asks a known person with a passkey to use it, not to pick an address', async () => {
    setup({
      world: { passkeys: { 'returning@example.com': 'cred-1' } },
    });
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    await typeCode('919513');
    expect(
      await screen.findByRole('button', { name: 'Use passkey' })
    ).toBeTruthy();
    expect(screen.queryByPlaceholderText('your-name')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Add passkey' })).toBeNull();
    click('Use passkey');
    await screen.findByTestId('signed-in');
  });

  it('keeps the verify step open on a wrong code', async () => {
    setup();
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    await screen.findByText('returning@example.com');
    await typeCode('000000');
    await screen.findByText('Invalid code. Please try again.');
    await typeCode('919513');
    await screen.findByTestId('signed-in');
  });

  // Every check counts against the auth service's per-address attempt limit.
  it('checks each entered code once, even when Verify is tapped after a miss', async () => {
    const { fake } = setup();
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    await screen.findByText('returning@example.com');
    for (const wrong of ['000000', '111111', '222222']) {
      await typeCode(wrong);
      await screen.findByText('Invalid code. Please try again.');
      expect(screen.getByLabelText(/one-time code/i)).toHaveProperty(
        'value',
        ''
      );
      click(/^Verify/);
    }
    await typeCode('919513');
    await screen.findByTestId('signed-in');
    expect(fake.calls().filter((call) => call.startsWith('verify:'))).toEqual([
      'verify:returning@example.com:000000',
      'verify:returning@example.com:111111',
      'verify:returning@example.com:222222',
      'verify:returning@example.com:919513',
    ]);
  });

  it('says to wait when code checks are rate-limited, and keeps the code to retry', async () => {
    const { fake } = setup({
      world: { codeAttempts: { 'returning@example.com': 5 } },
    });
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    await screen.findByText('returning@example.com');
    await typeCode('919513');
    await screen.findByText('Too many attempts. Wait a minute and try again.');
    expect(screen.queryByText('Invalid code. Please try again.')).toBeNull();
    expect(screen.getByLabelText(/one-time code/i)).toHaveProperty(
      'value',
      '919513'
    );

    fake.update((draft) => {
      draft.codeAttempts = {};
    });
    click(/^Verify/);
    await screen.findByTestId('signed-in');
  });

  it('asks for a password only for password accounts', async () => {
    setup({ world: { passwordAccounts: { 'demo@acme.com': 'hunter2' } } });
    click('Continue with email');
    await typeEmail('demo@acme.com');
    click('Continue');
    const password = await screen.findByPlaceholderText('Password');
    fireEvent.input(password, { target: { value: 'wrong' } });
    click('Continue');
    await screen.findByText(/Check your email and password/);
    fireEvent.input(password, { target: { value: 'hunter2' } });
    click('Continue');
    await screen.findByTestId('signed-in');
  });

  it('lets the user resend after the countdown', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { fake } = setup();
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    await screen.findByText('returning@example.com');
    expect(
      screen.getByRole('button', { name: /Resend \(15s\)/ })
    ).toHaveProperty('disabled', true);
    await vi.advanceTimersByTimeAsync(15_000);
    click('Resend');
    await waitFor(() =>
      expect(
        fake.calls().filter((c) => c === 'sendCode:returning@example.com')
      ).toHaveLength(2)
    );
  });

  it('goes back from verify to the email step, and from there to the picker', async () => {
    setup();
    click('Continue with email');
    await typeEmail('returning@example.com');
    click('Continue');
    const emailLine = await screen.findByText('returning@example.com');
    expect(emailLine.tagName).toBe('P');
    expect(emailLine.className).not.toContain('break-all');
    expect(emailLine.className).toContain('truncate');
    expect(screen.getByText('Enter the 6-digit code sent to')).toBeTruthy();
    expect(document.querySelectorAll('[data-otp-slot]')).toHaveLength(6);
    expect(document.body.textContent ?? '').not.toMatch(/[А-Яа-яЁё]/);
    const changeBtn = screen.getByRole('button', { name: 'Change email' });
    expect(changeBtn.className).toContain('border-0');
    expect(changeBtn.className).toContain('bg-transparent');
    click('Change email');
    await screen.findByPlaceholderText('name@company.com');
    click('Back to sign in');
    await screen.findByRole('button', { name: 'Continue with email' });
  });

  it('opens directly on the verify step for an email CTA return without resending, and clears errors on input', async () => {
    const { fake } = setup({
      initialEmail: 'returning@example.com',
      initialStep: 'verify',
      autoStart: false,
    });
    expect(await screen.findByText('returning@example.com')).toBeTruthy();
    expect(screen.getByText('Enter the 6-digit code sent to')).toBeTruthy();
    expect(
      fake.calls().filter((call) => call.startsWith('sendCode:'))
    ).toHaveLength(0);

    await typeCode('000000');
    await screen.findByText('Invalid code. Please try again.');
    expect(screen.queryByText('CODE COMPLETE')).toBeNull();

    await typeCode('9');
    expect(screen.queryByText('Invalid code. Please try again.')).toBeNull();

    await typeCode('919513');
    await screen.findByTestId('signed-in');
  });

  it('signs straight in from a dev persona link when the backend returns the code', async () => {
    setup({
      initialEmail: 'returning@example.com',
      autoStart: true,
      world: { autoCode: true },
    });
    await screen.findByTestId('signed-in');
  });

  it('maps raw server error JSON to a human-readable English message when sending fails (R-10)', async () => {
    setup({
      world: {
        failures: { sendCode: '{"message":"signup is not allowed"}' },
      },
    });
    click('Continue with email');
    await typeEmail('blocked@acme.com');
    click('Continue');
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toBe(
      'Registration is currently restricted. Try another email or request access.'
    );
    expect(alert.textContent).not.toContain('{');
    expect(alert.textContent).not.toContain('signup is not allowed');
  });
});

describe('canonical sign-in screen contract (R-00..R-11)', () => {
  afterEach(() => {
    setInterfaceLanguage('ru');
  });

  it('renders canonical RU/EN headings, untranslated tagline, RoxMark cover, arrow-only buttons, Lapis light, and zero forbidden copy', async () => {
    setInterfaceLanguage('ru');
    const { fake } = setup();
    void fake;

    // R-03 & R-11: Russian heading with translate="no"
    const h1 = screen.getByRole('heading', { level: 1 });
    expect(h1.textContent?.trim()).toBe('Welcome to Rox');
    expect(h1.getAttribute('translate')).toBe('no');

    // R-04 & R-11: Exact untranslated English tagline from OMP spec with translate="no"
    const expectedTagline =
      'One workspace - for you, agents and teams. AI-native and 2027-ready. Engineered for speed and security in Rust. Open source & free.';
    const findTagline = () =>
      screen.getByText(
        (_content, element) =>
          element?.tagName === 'P' &&
          element.textContent?.replace(/\s+/g, ' ').trim() === expectedTagline
      );
    const tagline = findTagline();
    expect(tagline.getAttribute('translate')).toBe('no');

    // R-02: The decorative entry animation must not be announced over the heading.
    const mark = document.querySelector('svg.rox-mark-cover');
    expect(mark?.closest('[aria-hidden="true"]')).toBeTruthy();

    // R-09: Forced light Lapis wrapper
    expect(
      document.querySelector('.onboarding-flow.onboarding-lapis-light')
    ).toBeTruthy();

    // Initial LoginPicker button is arrow-only with accessible label
    const pickerEmailBtn = screen.getByRole('button', {
      name: 'Continue with email',
    });
    expect(pickerEmailBtn.textContent?.trim()).toBe('');
    expect(pickerEmailBtn.getAttribute('aria-label')).toBe(
      'Continue with email'
    );
    expect(pickerEmailBtn.getAttribute('title')).toBe('Continue with email');
    expect(pickerEmailBtn.querySelectorAll('svg')).toHaveLength(1);

    // Advance to email step and verify R-05, R-06, R-07, R-08
    click('Continue with email');
    await screen.findByPlaceholderText('name@company.com');

    const continueBtn = screen.getByRole('button', { name: 'Continue' });
    expect(continueBtn.textContent?.trim()).toBe('');
    expect(continueBtn.getAttribute('aria-label')).toBe('Continue');
    expect(continueBtn.getAttribute('title')).toBe('Continue');
    expect(continueBtn.querySelectorAll('svg')).toHaveLength(1);

    const backBtn = screen.getByRole('button', { name: 'Back to sign in' });
    expect(backBtn.textContent?.trim()).toBe('');
    expect(backBtn.getAttribute('aria-label')).toBe('Back to sign in');
    expect(backBtn.getAttribute('title')).toBe('Back to sign in');
    expect(backBtn.querySelectorAll('svg')).toHaveLength(1);
    expect(backBtn.className).toContain('bg-transparent');
    expect(backBtn.className).toContain('border-0');
    expect(backBtn.className).toContain('text-ink/45');

    // R-05 & R-08: Zero forbidden legal/hint/translated/old-tagline strings in card DOM
    const bodyText = document.body.textContent ?? '';
    expect(bodyText).not.toMatch(
      /The open source workspace|Рабочее пространство с открытым исходным кодом|Продолжая|соглашаетесь|модифицированная версия|modified version|macro-inc\/macro|одноразов|one-time code/i
    );

    // R-03 & R-04 & R-11: English locale keeps tagline untranslated and updates lang
    setInterfaceLanguage('en');
    expect(document.documentElement.lang).toBe('en');
    expect(screen.getByRole('heading', { level: 1 }).textContent?.trim()).toBe(
      'Welcome to Rox'
    );
    expect(findTagline()).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Continue' })).toBeTruthy();
    expect(
      screen.getByRole('button', { name: 'Back to sign in' })
    ).toBeTruthy();
  });

  it('shares the animated vector between boot and tab before the app mounts', () => {
    const html = readFileSync(
      resolve(__dirname, '../../../../index.html'),
      'utf8'
    );
    expect(html).not.toContain('src="%ASSETS_PATH%/rox-mark.png"');
    expect(html).toContain('<img class="bs-mark" src="/rox-mark.svg?v=a82a6ec3a64f"');
    // The build base is `/app`: `%BASE_URL%x` would become `/appx`.
    expect(html).not.toContain('%BASE_URL%');
    expect(html).toContain('href="/rox-mark.svg?v=a82a6ec3a64f"');
    expect(html).toContain('href="/apple-touch-icon.png"');
    expect(html).toContain('href="/manifest.json"');
  });

  it('wires Kinetic Type word spans and hides the top-right notifications toggle', () => {
    setup();
    const kineticWords = Array.from(
      document.querySelectorAll<HTMLElement>('.kinetic-word')
    ).map((el) => el.textContent?.trim());
    expect(kineticWords).toEqual(['Welcome', 'to', 'Rox']);

    expect(
      document.querySelector('[data-onboarding-toasts-toggle]')
    ).toBeNull();
    expect(
      screen.queryByRole('button', { name: /Toasts:|Уведомления:/i })
    ).toBeNull();
  });
});

describe('single sign-on', () => {
  it('starts Apple with the page’s intent', async () => {
    const { fake } = setup({ intent: 'login', showApple: true });
    click('Continue with Apple');
    await screen.findByTestId('signed-in');
    expect(fake.calls()).toContain('sso:apple:login');
  });

  it('records the email choice as a sign-up click on /signup', () => {
    const { fake } = setup({ intent: 'signup' });
    click('Continue with email');
    expect(fake.events()).toContainEqual({
      event: 'sign_up_click',
      data: { method: 'email' },
    });
  });

  it('redeems the session code an SSO return put on the URL', async () => {
    setup({
      token: 'tok-1',
      world: { sessionTokens: { 'tok-1': 'sso@acme.com' } },
    });
    await screen.findByText('sso@acme.com new');
  });

  // The desktop app is already parked on the signed-out route when the
  // `macro://` auth callback comes back, so the session code arrives as a
  // query-only navigation that never remounts this view.
  it('redeems a session code that arrives after mount', async () => {
    const { setToken } = setupWithTokenSignal({
      world: { sessionTokens: { 'tok-deep-link': 'sso@acme.com' } },
    });
    await screen.findByRole('button', { name: 'Continue with email' });

    setToken('tok-deep-link');

    await screen.findByText('sso@acme.com new');
  });

  it('redeems a late session code only once', async () => {
    const { fake, setToken } = setupWithTokenSignal({
      world: { sessionTokens: { 'tok-deep-link': 'sso@acme.com' } },
    });
    setToken('tok-deep-link');
    await screen.findByText('sso@acme.com new');

    setToken('tok-deep-link');

    await waitFor(() =>
      expect(
        fake.calls().filter((call) => call === 'redeem:tok-deep-link')
      ).toHaveLength(1)
    );
  });

  // Redemption re-primes the session after the network call, so it can reject
  // rather than answer false — that must still tell the user.
  it('reports a session code whose redemption throws', async () => {
    const consoleError = vi
      .spyOn(console, 'error')
      .mockImplementation(() => {});
    const { fake, setToken } = setupWithTokenSignal({
      redeem: () => Promise.reject(new Error('network down')),
    });

    setToken('tok-deep-link');

    await waitFor(() =>
      expect(fake.notifications()).toEqual([
        'Could not sign in. Please try again.',
      ])
    );
    consoleError.mockRestore();
  });

  it('reports a session code that cannot be redeemed', async () => {
    const { fake } = setup({ token: 'expired' });
    await waitFor(() =>
      expect(fake.notifications()).toEqual([
        'Could not sign in. Please try again.',
      ])
    );
    expect(
      screen.getByRole('button', { name: 'Continue with email' })
    ).toBeTruthy();
  });
});

let googleSignup: Promise<void> | undefined;

function Journey(props: SignupJourneySlots) {
  return (
    <section>
      <button
        type="button"
        onClick={() => {
          googleSignup = props.onGoogle();
        }}
      >
        Connect work email
      </button>
      <button type="button" onClick={props.onSignIn}>
        Sign in instead
      </button>
      <p data-testid="showing-email">{String(props.showingEmail)}</p>
      {props.emailForm}
    </section>
  );
}

describe('desktop sign-up', () => {
  it('hands onboarding’s slides a Google sign-up and no email form until chosen', async () => {
    const { fake } = setup({
      intent: 'signup',
      signupJourney: (slots) => <Journey {...slots} />,
    });
    expect(screen.getByTestId('showing-email').textContent).toBe('false');
    expect(screen.queryByPlaceholderText('name@company.com')).toBeNull();
    click('Connect work email');
    expect(screen.queryByTestId('signed-in')).toBeNull();
    await googleSignup;
  });

  it('shows the email form inside the slides for an emailed sign-up link', () => {
    setup({
      intent: 'signup',
      initialEmail: 'invitee@acme.com',
      signupJourney: (slots) => <Journey {...slots} />,
    });
    expect(screen.getByTestId('showing-email').textContent).toBe('true');
    expect(screen.getByDisplayValue('invitee@acme.com')).toBeTruthy();
  });

  it('lets the slides send a returning visitor to sign in', () => {
    const { signIn } = setup({
      intent: 'signup',
      signupJourney: (slots) => <Journey {...slots} />,
    });
    fireEvent.click(screen.getByRole('button', { name: 'Sign in instead' }));
    expect(signIn).toHaveBeenCalledOnce();
  });

  it('holds a pending frame while the session resolves, then shows the signed-out slides', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    renderWithFakeAuth(
      () => (
        <AuthView
          intent="signup"
          showApple={false}
          compact={false}
          signupJourney={(slots) => <Journey {...slots} />}
          pending={() => <p data-testid="pending">Loading</p>}
          signedIn={() => <p data-testid="signed-in" />}
        />
      ),
      {},
      { sessionLatencyMs: 300 }
    );
    expect(screen.getByTestId('pending')).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: 'Connect work email' })
    ).toBeNull();
    await vi.advanceTimersByTimeAsync(300);
    await screen.findByRole('button', { name: 'Connect work email' });
    expect(screen.queryByTestId('pending')).toBeNull();
  });
});

describe('after a failed provider sign-in', () => {
  it('opens on the email step, says why, and still sends a code', async () => {
    const { fake } = setup({
      intent: 'signup',
      ssoFallbackNotice:
        'Your organization needs an administrator to approve Rox. Continue with email.',
    });
    expect(
      screen.getByText(
        'Your organization needs an administrator to approve Rox. Continue with email.'
      )
    ).toBeTruthy();
    expect(screen.queryByRole('button', { name: /Microsoft/i })).toBeNull();
    await typeEmail('ada@example.com');
    click('Continue');
    await waitFor(() =>
      expect(fake.calls()).toContain('sendCode:ada@example.com')
    );
  });
});
