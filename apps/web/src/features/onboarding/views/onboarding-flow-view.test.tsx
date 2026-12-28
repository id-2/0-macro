import type {
  RoutineSuggestion,
  Surface,
} from '@service-scheduled-action/generated/schemas';
import { cleanup, fireEvent, screen, waitFor } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CheckoutHandoff, CheckoutReturn } from '../core/checkout';
import type { EmailAccount } from '../core/email-accounts';
import type { OnboardingStep } from '../core/steps';
import {
  readSavedStep,
  recordEmailCodeSignup,
  saveSignupDraft,
  saveStep,
} from '../primitives/flow-storage';
import {
  defaultFakeWorld,
  FAKE_INVITER_ID,
  FAKE_VIEWER_ID,
  type FakeOnboardingWorld,
} from '../tests/fake-onboarding-context';
import { renderInviteOfferStub } from '../tests/invite-offer-stub';
import {
  renderWithFakeOnboarding,
  stubOnboardingBrowser,
} from '../tests/render';
import { OnboardingFlowView } from './onboarding-flow-view';

const localMode = vi.hoisted(() => ({ enabled: false }));
vi.mock(import('@core/constant/featureFlags'), async (importOriginal) => ({
  ...(await importOriginal()),
  get LOCAL_ONLY() {
    return localMode.enabled;
  },
}));
function catalogSuggestion(
  id: string,
  key: string,
  options: {
    onByDefault?: boolean;
    from?: 'for_you' | 'macro';
    reason?: string;
    surface?: Surface;
  } = {}
): RoutineSuggestion {
  const from = options.from ?? 'for_you';
  return {
    id,
    kind: 'catalog',
    key,
    knobs: {},
    from,
    surfaces: [options.surface ?? 'email'],
    reason: from === 'for_you' ? (options.reason ?? null) : null,
    keepProbability: from === 'for_you' ? 0.9 : null,
    onByDefault: options.onByDefault ?? false,
  };
}

/** A team someone else owns, which the viewer joined. */
const ACME = { name: 'Acme', ownerId: FAKE_INVITER_ID };

function inbox(address: string): EmailAccount {
  return { address, isPrimary: true, ownerId: FAKE_VIEWER_ID };
}

function draftedSuggestion(id: string, name: string): RoutineSuggestion {
  return {
    id,
    kind: 'routine',
    routine: {
      name,
      description: 'Every Friday, list the week’s deliveries.',
      kind: 'Agent',
      trigger: { type: 'events', filters: [{ events: ['task.created'] }] },
      task: { steps: [] },
      enabled: false,
    },
    from: 'for_you',
    surfaces: ['crm'],
    reason: 'Suppliers write every week.',
    keepProbability: 0.95,
    // Even marked, a drafted routine is never switched on for the person.
    onByDefault: true,
  };
}

beforeEach(() => {
  localMode.enabled = false;
  sessionStorage.clear();
  localStorage.clear();
  stubOnboardingBrowser();
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function setup(
  options: {
    world?: Partial<FakeOnboardingWorld>;
    /** Includes legacy names the flow must migrate. */
    resume?: string;
    /** Raw `?step` value, including unknown names. */
    step?: string;
    next?: string;
    checkoutReturn?: CheckoutReturn;
    /** Keeps only the team list loading this long. */
    teamsLatencyMs?: number;
    /** Overrides inbox/GitHub connect side effects (e.g. a cancelled modal). */
    roundTrip?: (apply: () => void) => Promise<void>;
    /** How the host hands off checkout; the web page leaves by default. */
    checkoutHandoff?: CheckoutHandoff;
  } = {}
) {
  if (options.resume)
    saveStep(FAKE_VIEWER_ID, options.resume as OnboardingStep);
  const navigate = vi.fn();
  const redirect = vi.fn(
    (_url: string): CheckoutHandoff => options.checkoutHandoff ?? 'page-leaving'
  );
  const signedOut = vi.fn();
  const { fake } = renderWithFakeOnboarding(
    () => (
      <OnboardingFlowView
        next={options.next}
        step={options.step}
        checkoutReturn={options.checkoutReturn}
        onNavigate={navigate}
        onRedirect={redirect}
        onSignedOut={signedOut}
        renderInviteOffer={renderInviteOfferStub}
      />
    ),
    options.world,
    { teamsLatencyMs: options.teamsLatencyMs, roundTrip: options.roundTrip }
  );
  return { fake, navigate, redirect, signedOut };
}

const heading = (name: string | RegExp) =>
  screen.findByRole('heading', { name, level: 1 });
const click = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole('button', { name }));

describe('onboarding flow', () => {
  it('claims a valid @rox.one handle inline on welcome before advancing straight to work', async () => {
    const world = defaultFakeWorld();
    if (world.viewer) world.viewer.handle = undefined;
    const { fake } = setup({ world, resume: 'handle' });

    await heading('Создайте рабочее пространство');
    expect(
      screen.queryByRole('heading', { name: 'Придумайте имя Rox.' })
    ).toBeNull();
    const start = screen.getByRole('button', { name: 'Начать' });
    expect(start.hasAttribute('disabled')).toBe(true);
    expect(screen.getByText('@rox.one')).toBeTruthy();

    const input = screen.getByLabelText('Имя пользователя') as HTMLInputElement;
    fireEvent.input(input, { target: { value: 'Kate' } });
    expect(input.value).toBe('Kate');
    expect(start.hasAttribute('disabled')).toBe(true);
    fireEvent.input(input, { target: { value: ' STATS ' } });
    expect(input.value).toBe('stats');
    expect(start.hasAttribute('disabled')).toBe(true);
    fireEvent.input(input, { target: { value: ' Ada ' } });
    expect(input.value).toBe('ada');
    expect(start.hasAttribute('disabled')).toBe(false);
    click('Начать');

    await heading(/Подключите рабочую/);
    expect(fake.calls()).toContain('claimHandle:ada');
    expect(fake.calls()).toContain('applyAccent:#7abde5');
    expect(fake.world.viewer?.handle).toBe('ada');
  });

  it('keeps the user on welcome with an error if inline handle claiming fails', async () => {
    const world = defaultFakeWorld();
    if (world.viewer) world.viewer.handle = undefined;
    const { fake } = setup({ world });
    vi.spyOn(fake.context, 'claimHandle').mockRejectedValueOnce(
      new Error('Это имя пользователя уже занято. Выберите другое.')
    );

    await heading('Создайте рабочее пространство');
    fireEvent.input(screen.getByLabelText('Имя пользователя'), {
      target: { value: 'taken' },
    });
    click('Начать');

    await screen.findByText(
      'Это имя пользователя уже занято. Выберите другое.'
    );
    expect(
      screen.getByRole('heading', { name: 'Создайте рабочее пространство' })
    ).toBeTruthy();
    expect(fake.calls().some((c) => c.startsWith('applyAccent:'))).toBe(false);
  });

  it('welcomes someone who joined a team to it, never showing workspace creation first', async () => {
    const { fake } = setup({
      world: { teams: [{ name: 'Northwind', ownerId: FAKE_INVITER_ID }] },
      teamsLatencyMs: 20,
    });

    // The flow is ready but the team list is still being confirmed.
    expect(screen.getByRole('status', { name: 'Loading setup' })).toBeTruthy();
    expect(
      screen.queryByRole('heading', { name: 'Создайте рабочее пространство' })
    ).toBeNull();

    await heading('Добро пожаловать в Northwind');
    expect(
      screen.getByText(
        'Выберите акцентный цвет. Дальше вы подключите свои аккаунты и инструменты.'
      )
    ).toBeTruthy();
    expect(screen.queryByText(/пригласите коллег/)).toBeNull();
    fireEvent.click(screen.getByRole('radio', { name: 'Небесный' }));
    click('Начать');
    expect(fake.calls()).toContain('applyAccent:#7abde5');
    await heading(/Подключите рабочую/);
    expect(screen.queryByText('Привлечено $30M+')).toBeNull();
    expect(screen.queryByText('Открытый исходный код')).toBeNull();
  });

  it('keeps workspace creation for the owner of their own team', async () => {
    setup({ world: { teams: [{ name: 'Mine', ownerId: FAKE_VIEWER_ID }] } });
    await heading('Создайте рабочее пространство');
    expect(
      screen.queryByRole('heading', { name: /Добро пожаловать/ })
    ).toBeNull();
  });

  it('uses Lapis light palette, defaults to Sky accent, and hides Pearl even in dark app mode', async () => {
    document.documentElement.dataset.themeLight = 'false';
    localStorage.setItem(
      'macro-workspace-intro-appearance',
      JSON.stringify({ color: 'Pearl' })
    );
    try {
      setup();
      await heading('Создайте рабочее пространство');
      const flowRoot = document.querySelector('.onboarding-flow');
      expect(flowRoot?.getAttribute('data-theme-light')).toBe('true');
      expect(screen.queryByRole('radio', { name: 'Жемчужный' })).toBeNull();
      await waitFor(() =>
        expect(
          (screen.getByRole('radio', { name: 'Небесный' }) as HTMLInputElement)
            .checked
        ).toBe(true)
      );
    } finally {
      delete document.documentElement.dataset.themeLight;
    }
  });

  it('welcomes to Rox, promising neither, when the team list cannot load', async () => {
    setup({
      world: {
        teams: [{ name: 'Northwind', ownerId: FAKE_INVITER_ID }],
        failures: { teams: 'Offline' },
      },
    });
    await heading('Добро пожаловать в Rox');
    expect(
      screen.getByText(
        'Выберите акцентный цвет. Дальше вы подключите свои аккаунты и инструменты.'
      )
    ).toBeTruthy();
    expect(
      screen.queryByRole('heading', { name: 'Создайте рабочее пространство' })
    ).toBeNull();
    click('Начать');
    await heading(/Подключите рабочую/);
    expect(screen.queryByText('Привлечено $30M+')).toBeNull();
  });

  it('walks every kept step and finishes with Free', async () => {
    const { fake, navigate, redirect } = setup({ next: '/channel/launch' });

    await heading('Создайте рабочее пространство');
    fireEvent.click(screen.getByRole('radio', { name: 'Небесный' }));
    click('Начать');
    expect(fake.calls()).toContain('applyAccent:#7abde5');

    await heading(/Подключите рабочую/);
    expect(
      screen.queryByText('Which features do you want to try first?')
    ).toBeNull();
    expect(screen.queryByText('Привлечено $30M+')).toBeNull();
    expect(
      screen.queryByRole('heading', {
        name: 'Рабочее пространство, которому можно доверять.',
      })
    ).toBeNull();
    click('Импортировать рабочую почту');
    await screen.findByText('ada@acme.com');
    click('Продолжить');

    await heading(/Добавьте личную/);
    click('Пропустить пока');

    await heading('Подключите инструменты.');
    click('Connect Linear');
    await screen.findByRole('button', { name: 'Connected to Linear' });
    click('Продолжить');

    await heading('Создайте организацию.');
    expect(screen.getByDisplayValue('Acme')).toBeTruthy();
    expect(screen.getByDisplayValue('acme')).toBeTruthy();
    expect(screen.getByDisplayValue('grace@acme.com')).toBeTruthy();
    click('Создать организацию и пригласить 2');
    await screen.findByText('Вы в команде Acme');
    expect(fake.calls()).toContain(
      'createTeam:Acme:grace@acme.com,alan@acme.com'
    );
    click('Продолжить');

    await waitFor(() =>
      expect(navigate).toHaveBeenCalledWith('/channel/launch')
    );
    // Completing flips the viewer to complete; the flow must not leave twice.
    const settled = Promise.withResolvers<void>();
    setTimeout(settled.resolve, 0);
    await settled.promise;
    expect(navigate).toHaveBeenCalledOnce();
    expect(redirect).not.toHaveBeenCalled();
    expect(
      fake.calls().filter((call) => call === 'completeOnboarding')
    ).toHaveLength(1);
    expect(fake.world.viewer?.tutorialComplete).toBe(true);
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_completed',
      data: {
        plan: 'free',
        plan_skipped: false,
        emails_connected: 1,
        connectors_connected: ['linear'],
      },
    });
    expect(
      fake
        .events()
        .filter((e) => e.event === 'onboarding_v4_step')
        .map((e) => e.data)
    ).toContainEqual({ step: 'personal', index: 2, state: 'skipped' });
    expect(screen.queryByText('Get more with Pro.')).toBeNull();
    expect(screen.queryByText('Claude и GPT бесплатно на 30 дней.')).toBeNull();
  });

  it('skips the personal account when the work account was skipped', async () => {
    setup({ resume: 'work' });
    await heading(/Подключите рабочую/);
    click('Пропустить пока');
    await heading('Подключите инструменты.');
  });

  it('lets a work domain create an organization with address and close domain join', async () => {
    const { fake } = setup({ resume: 'team' });
    await heading('Создайте организацию.');
    await screen.findByDisplayValue('Acme');
    expect(screen.getByDisplayValue('acme')).toBeTruthy();

    const domainJoin = screen.getByRole('switch', {
      name: /^Разрешить присоединение с почтой @acme.com/,
    });
    expect((domainJoin as HTMLInputElement).checked).toBe(true);

    fireEvent.click(domainJoin);
    click('Создать организацию и пригласить 2');
    await waitFor(() =>
      expect(fake.calls()).toContain(
        'createTeam:Acme:grace@acme.com,alan@acme.com:closed'
      )
    );
  });

  it('explains each domain switch without toggling it', async () => {
    setup({ resume: 'team' });
    await heading('Создайте организацию.');
    await screen.findByDisplayValue('Acme');

    const domainJoin = screen.getByRole('switch', {
      name: /^Разрешить присоединение с почтой @acme.com/,
    }) as HTMLInputElement;
    const joinInfo = screen.getByRole('button', {
      name: 'О присоединении по домену',
    });
    expect(joinInfo.getAttribute('aria-description')).toMatch(
      /автоматически присоединятся/
    );
    expect(
      screen
        .getByRole('button', { name: 'О письме для команды' })
        .getAttribute('aria-description')
    ).toMatch(/которых ещё нет в Rox/);

    fireEvent.click(joinInfo);
    expect(domainJoin.checked).toBe(true);
    // The info button stays out of the switch's accessible name.
    expect(
      screen.queryByRole('switch', { name: /О присоединении по домену/ })
    ).toBeNull();
  });

  it('notifies the domain only while domain join is on', async () => {
    const { fake } = setup({ resume: 'team' });
    await heading('Создайте организацию.');
    await screen.findByDisplayValue('Acme');

    const domainJoin = screen.getByRole('switch', {
      name: /^Разрешить присоединение с почтой @acme.com/,
    }) as HTMLInputElement;
    const notify = screen.getByRole('switch', {
      name: /^Сообщить коллегам по почте/,
    }) as HTMLInputElement;
    expect(notify.checked).toBe(true);
    expect(notify.disabled).toBe(false);

    // Without domain join the notice can't go out, so it reads as off.
    fireEvent.click(domainJoin);
    await waitFor(() => expect(notify.disabled).toBe(true));
    expect(notify.checked).toBe(false);

    // Turning domain join back on restores the earlier choice.
    fireEvent.click(domainJoin);
    await waitFor(() => expect(notify.disabled).toBe(false));
    expect(notify.checked).toBe(true);

    fireEvent.click(notify);
    click('Создать организацию и пригласить 2');
    await waitFor(() =>
      expect(fake.calls()).toContainEqual(
        expect.stringMatching(/^createTeam:Acme:[^:]+:quiet$/)
      )
    );
    expect(fake.events()).toContainEqual(
      expect.objectContaining({
        event: 'onboarding_v4_team',
        data: expect.objectContaining({
          action: 'created',
          allow_domain_join: true,
          notify_domain: false,
        }),
      })
    );
  });

  it('shows the created team with its invite link before continuing', async () => {
    const { fake, navigate } = setup({ resume: 'team' });
    await heading('Создайте организацию.');
    click('Создать организацию и пригласить 2');
    await screen.findByText('Вы в команде Acme');
    expect(fake.world.teams).toEqual([
      { name: 'Acme', ownerId: FAKE_VIEWER_ID },
    ]);

    click('Скопировать ссылку-приглашение');
    await waitFor(() =>
      expect(fake.events()).toContainEqual({
        event: 'onboarding_v4_team',
        data: { action: 'invite_link_copied' },
      })
    );
    expect(fake.calls()).toContain('copyTeamInviteLink');
    expect(fake.events()).toContainEqual(
      expect.objectContaining({
        event: 'onboarding_v4_team',
        data: expect.objectContaining({ action: 'created', invites_sent: 2 }),
      })
    );

    click('Продолжить');
    await waitFor(() => expect(navigate).toHaveBeenCalledWith('/home'));
    expect(screen.queryByText('Claude и GPT бесплатно на 30 дней.')).toBeNull();
  });

  it('keeps the on-team panel when copying the invite link fails', async () => {
    const { fake } = setup({
      resume: 'team',
      world: {
        teams: [ACME],
        failures: { teamInviteLink: 'Not an admin' },
      },
    });
    await screen.findByText('Вы в команде Acme');
    click('Скопировать ссылку-приглашение');
    await waitFor(() => expect(fake.calls()).toContain('copyTeamInviteLink'));
    expect(fake.events().map((e) => e.data)).not.toContainEqual({
      action: 'invite_link_copied',
    });
    expect(
      screen
        .getByRole('button', { name: 'Скопировать ссылку-приглашение' })
        .hasAttribute('disabled')
    ).toBe(false);
  });

  it('lets personal addresses choose organization name and rox.one/@handle without auto-creating', async () => {
    const { fake } = setup({
      resume: 'team',
      world: { record: { status: 'active', suggestedTeamDomain: undefined } },
    });
    await heading('Создайте организацию.');
    expect(fake.calls().some((c) => c.startsWith('createTeam'))).toBe(false);
    expect(screen.getByText('Название организации')).toBeTruthy();
    expect(screen.getByText('Адрес организации на rox.one')).toBeTruthy();
    expect(screen.queryByRole('switch')).toBeNull();

    const submit = screen.getByRole('button', { name: 'Создать организацию' });
    expect(submit.hasAttribute('disabled')).toBe(true);

    const nameInput = document.getElementById('team-name') as HTMLInputElement;
    const handleInput = document.getElementById(
      'team-handle'
    ) as HTMLInputElement;
    expect(nameInput).toBeTruthy();
    expect(handleInput).toBeTruthy();

    // Cyrillic name auto-suggests a clean Latin handle + live profile URL
    fireEvent.input(nameInput, { target: { value: 'Студия Рокс' } });
    expect(handleInput.value).toBe('studiya-roks');
    expect(screen.getByText('https://rox.one/@studiya-roks')).toBeTruthy();
    expect(submit.hasAttribute('disabled')).toBe(false);

    // User can customize the handle explicitly
    fireEvent.input(handleInput, { target: { value: 'rox-studio' } });
    expect(screen.getByText('https://rox.one/@rox-studio')).toBeTruthy();

    click('Создать организацию');
    await screen.findByText('Вы в команде Студия Рокс');
    expect(fake.calls()).toContain('createTeam:Студия Рокс::closed');
    expect(
      await screen.findByText('Организация «Студия Рокс» создана')
    ).toBeTruthy();
  });

  it('keeps the team form when the onboarding record fails to load', async () => {
    setup({
      resume: 'team',
      world: {
        record: { status: 'active', suggestedTeamDomain: undefined },
        failures: { record: 'Read failed' },
      },
    });
    await heading('Создайте организацию.');
    expect(screen.queryByText('Пригласите друзей.')).toBeNull();
    expect(screen.getByText('Название организации')).toBeTruthy();
  });

  it('lets personal addresses skip organization creation', async () => {
    const { fake, navigate } = setup({
      resume: 'team',
      world: { record: { status: 'active', suggestedTeamDomain: undefined } },
    });
    await heading('Создайте организацию.');
    click('Пропустить пока');
    await waitFor(() => expect(navigate).toHaveBeenCalledWith('/home'));
    expect(fake.calls().some((c) => c.startsWith('createTeam'))).toBe(false);
    expect(
      fake
        .events()
        .filter((e) => e.event === 'onboarding_v4_step')
        .map((e) => e.data)
    ).toContainEqual(
      expect.objectContaining({ step: 'team', state: 'skipped' })
    );
  });

  it('opens a kept step link and migrates removed security or plan links', async () => {
    const { fake } = setup({ step: 'tools' });
    await heading('Подключите инструменты.');
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_started',
      data: { signup_method: 'email_code', entry_step: 'tools' },
    });
    cleanup();
    localStorage.clear();
    sessionStorage.clear();
    setup({ step: 'security' });
    await heading(/Подключите рабочую/);
    expect(screen.queryByText('Привлечено $30M+')).toBeNull();
    expect(
      screen.queryByRole('heading', {
        name: 'Рабочее пространство, которому можно доверять.',
      })
    ).toBeNull();
    cleanup();
    localStorage.clear();
    sessionStorage.clear();
    setup({ step: 'plan' });
    await heading('Создайте организацию.');
    expect(screen.queryByText('Get more with Pro.')).toBeNull();
    expect(screen.queryByText('Claude и GPT бесплатно на 30 дней.')).toBeNull();
  });

  it('shows a connected work inbox when the link opens that step', async () => {
    setup({
      step: 'work',
      world: {
        emailAccounts: [
          {
            address: 'ada@acme.com',
            isPrimary: true,
            ownerId: FAKE_VIEWER_ID,
          },
        ],
      },
    });
    await heading(/Подключите рабочую/);
    expect(screen.getByText('Рабочая почта подключена')).toBeTruthy();
    expect(screen.getByText('ada@acme.com')).toBeTruthy();
  });

  it('ignores an unknown step link and starts at welcome', async () => {
    setup({ step: 'not-a-step' });
    await heading('Создайте рабочее пространство');
    expect(readSavedStep(FAKE_VIEWER_ID)).toBe('welcome');
  });

  it('prefers saved progress over the step link', async () => {
    setup({ resume: 'team', step: 'plan' });
    await heading('Создайте организацию.');
  });

  it('ignores a legacy checkout return and resumes saved progress', async () => {
    setup({
      resume: 'work',
      step: 'team',
      checkoutReturn: { t: 'success', tier: 'premium' },
    });
    await heading(/Подключите рабочую/);
    expect(screen.queryByText('Get more with Pro.')).toBeNull();
    expect(screen.queryByText('Your workspace is ready.')).toBeNull();
    expect(screen.queryByText('Claude и GPT бесплатно на 30 дней.')).toBeNull();
  });

  it('keeps a deep-linked step after the link is gone and the session is new', async () => {
    setup({ step: 'tools' });
    await heading('Подключите инструменты.');
    expect(readSavedStep(FAKE_VIEWER_ID)).toBe('tools');
    cleanup();
    sessionStorage.clear();
    setup();
    await heading('Подключите инструменты.');
    expect(localStorage.getItem('onboarding-flow-step')).toContain(
      '"step":"tools"'
    );
    expect(sessionStorage.getItem('onboarding-flow-step')).toBeNull();
  });

  it('resumes a step that was saved in sessionStorage before the move', async () => {
    sessionStorage.setItem(
      'onboarding-flow-step',
      JSON.stringify({ user: FAKE_VIEWER_ID, step: 'personal' })
    );
    setup();
    await heading(/Добавьте личную/);
    expect(localStorage.getItem('onboarding-flow-step')).toContain('personal');
    expect(sessionStorage.getItem('onboarding-flow-step')).toBeNull();
  });

  it('resumes the saved step, and Back returns to the previous one', async () => {
    setup({ resume: 'team' });
    await heading('Создайте организацию.');
    click('Вернуться на предыдущий шаг');
    await heading('Подключите инструменты.');
    expect(readSavedStep(FAKE_VIEWER_ID)).toBe('tools');
  });

  it('resumes Google sign-up at work ahead of saved progress and a step link', async () => {
    saveSignupDraft({ step: 'work', accent: '#f77d67', authenticating: true });
    setup({ resume: 'team', step: 'plan' });
    await heading(/Подключите рабочую/);
  });

  it('resumes at the work step after Google sign-up and applies the chosen accent', async () => {
    saveSignupDraft({ step: 'work', accent: '#f77d67', authenticating: true });
    const { fake } = setup();
    await heading(/Подключите рабочую/);
    expect(fake.world.accent).toBe('#f77d67');
  });

  it('does not open a plan step for a legacy checkout return', async () => {
    const { navigate, redirect } = setup({
      resume: 'welcome',
      checkoutReturn: { t: 'success', tier: 'premium' },
      world: { webhookPollsRemaining: 1 },
    });
    await heading('Создайте рабочее пространство');
    expect(
      screen.queryByRole('button', { name: 'Начать 30 дней бесплатно' })
    ).toBeNull();
    expect(redirect).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
  });

  it('preserves team inputs and focus when onboarding suggestions refresh', async () => {
    const { fake } = setup({ resume: 'team' });
    await heading('Создайте организацию.');
    const name = screen.getByDisplayValue('Acme');
    const email = screen.getByLabelText('Коллегу 1 email');
    fireEvent.input(name, { target: { value: 'My workspace' } });
    fireEvent.input(email, { target: { value: 'chosen@example.com' } });
    email.focus();

    fake.update((world) => {
      world.record.suggestedTeamDomain = 'updated.example.com';
      world.contacts.push('new@updated.example.com');
    });

    await waitFor(() => {
      expect(screen.getByDisplayValue('My workspace')).toBe(name);
      expect(screen.getByDisplayValue('chosen@example.com')).toBe(email);
      expect(document.activeElement).toBe(email);
    });
  });

  it('joins a pending team invite instead of creating a team', async () => {
    const { fake } = setup({
      resume: 'team',
      world: { invites: [{ id: 'inv-1', invitedBy: 'Grace' }] },
    });
    await screen.findByText('Grace invited you to their team');
    click('Join');
    await screen.findByText("Вы в команде Grace's team");
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_team',
      data: { action: 'joined_invite' },
    });
  });

  it('passes over the team step for someone who already joined a team', async () => {
    const { fake, navigate } = setup({
      resume: 'tools',
      world: { teams: [ACME] },
    });
    await heading('Подключите инструменты.');
    click('Продолжить');
    await waitFor(() =>
      expect(navigate).toHaveBeenCalledExactlyOnceWith('/home')
    );
    expect(screen.queryByText('Вы в команде Acme')).toBeNull();
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_team',
      data: { action: 'already_on_team' },
    });
    expect(fake.events()).toContainEqual(
      expect.objectContaining({
        event: 'onboarding_v4_completed',
        data: expect.objectContaining({ plan: 'free' }),
      })
    );
  });

  it('finishes free from the tools step for a licensed team member', async () => {
    const { navigate } = setup({
      resume: 'tools',
      world: {
        teams: [ACME],
        viewer: {
          id: FAKE_VIEWER_ID,
          email: 'ada@acme.com',
          tutorialComplete: false,
          licensed: true,
        },
      },
    });
    await heading('Подключите инструменты.');
    click('Продолжить');
    await waitFor(() =>
      expect(navigate).toHaveBeenCalledExactlyOnceWith('/home')
    );
    expect(screen.queryByText('Вы в команде Acme')).toBeNull();
  });

  it('confirms an existing team membership', async () => {
    const { fake } = setup({
      resume: 'team',
      world: { teams: [ACME] },
    });
    await screen.findByText('Вы в команде Acme');
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_team',
      data: { action: 'already_on_team' },
    });
  });

  it('finishes free from a legacy plan save without plan or Pro offers', async () => {
    const { fake, navigate, redirect } = setup({
      resume: 'plan',
      world: {
        teams: [ACME],
        viewer: {
          id: FAKE_VIEWER_ID,
          email: 'ada@acme.com',
          tutorialComplete: false,
          licensed: true,
        },
      },
    });
    await waitFor(() =>
      expect(navigate).toHaveBeenCalledExactlyOnceWith('/home')
    );
    expect(fake.calls()).toContain('completeOnboarding');
    expect(
      screen.queryByRole('button', { name: 'Начать 30 дней бесплатно' })
    ).toBeNull();
    expect(screen.queryByRole('table')).toBeNull();
    expect(
      screen.queryByRole('button', { name: 'Продолжить с Free' })
    ).toBeNull();
    expect(screen.queryByText('Get more with Pro.')).toBeNull();
    expect(redirect).not.toHaveBeenCalled();
  });

  it('finishes a licensed member directly on the team step while saving', async () => {
    const { fake, navigate } = setup({
      resume: 'team',
      world: {
        teams: [ACME],
        viewer: {
          id: FAKE_VIEWER_ID,
          email: 'ada@acme.com',
          tutorialComplete: false,
          licensed: true,
        },
      },
    });
    const completion = Promise.withResolvers<{ t: 'completed' }>();
    const save = vi
      .spyOn(fake.context, 'completeOnboarding')
      .mockReturnValue(completion.promise);
    await heading('Создайте организацию.');
    click('Продолжить');

    const opening = await screen.findByRole('button', {
      name: 'Открываем рабочее пространство…',
    });
    expect(opening.hasAttribute('disabled')).toBe(true);
    expect(
      screen.getByRole('heading', { name: 'Создайте организацию.' })
    ).toBeTruthy();
    expect(screen.queryByText('Your workspace is ready.')).toBeNull();
    expect(readSavedStep(FAKE_VIEWER_ID)).toBe('team');
    expect(save).toHaveBeenCalledOnce();
    expect(navigate).not.toHaveBeenCalled();

    completion.resolve({ t: 'completed' });
    await waitFor(() =>
      expect(navigate).toHaveBeenCalledExactlyOnceWith('/home')
    );
  });

  it('finishes a free team member on Free without offering a plan', async () => {
    const { fake, navigate, redirect } = setup({
      resume: 'team',
      world: { teams: [ACME] },
    });
    await heading('Создайте организацию.');
    click('Продолжить');

    await waitFor(() =>
      expect(navigate).toHaveBeenCalledExactlyOnceWith('/home')
    );
    expect(screen.queryByRole('table')).toBeNull();
    expect(
      screen.queryByRole('button', { name: 'Начать 30 дней бесплатно' })
    ).toBeNull();
    expect(redirect).not.toHaveBeenCalled();
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_team',
      data: { action: 'already_on_team' },
    });
  });

  it('lets a licensed member retry a failed save from the team step', async () => {
    const { fake, navigate } = setup({
      resume: 'team',
      world: {
        teams: [ACME],
        viewer: {
          id: FAKE_VIEWER_ID,
          email: 'ada@acme.com',
          tutorialComplete: false,
          licensed: true,
        },
        failures: { completion: 'Save failed' },
      },
    });
    await heading('Создайте организацию.');
    click('Продолжить');
    await waitFor(() => expect(fake.notifications()).toHaveLength(1));
    expect(
      screen.getByRole('heading', { name: 'Создайте организацию.' })
    ).toBeTruthy();
    expect(
      screen
        .getByRole('button', { name: 'Продолжить' })
        .hasAttribute('disabled')
    ).toBe(false);
    expect(navigate).not.toHaveBeenCalled();
    fake.update((world) => {
      delete world.failures.completion;
    });
    click('Продолжить');
    await waitFor(() =>
      expect(navigate).toHaveBeenCalledExactlyOnceWith('/home')
    );
  });

  it('sends a signed-out visitor to sign in', async () => {
    const { signedOut } = setup({ world: { viewer: null } });
    await waitFor(() => expect(signedOut).toHaveBeenCalled());
  });

  it('leaves immediately when onboarding is already complete', async () => {
    const { navigate } = setup({
      next: '/md/doc',
      world: {
        viewer: {
          id: FAKE_VIEWER_ID,
          email: 'ada@acme.com',
          tutorialComplete: true,
          licensed: false,
        },
      },
    });
    await waitFor(() => expect(navigate).toHaveBeenCalledWith('/md/doc'));
  });

  it('repairs the tutorial flag when the server already completed onboarding', async () => {
    const { fake, navigate } = setup({
      world: {
        record: { status: 'completed', suggestedTeamDomain: undefined },
      },
    });
    await waitFor(() => expect(fake.calls()).toContain('repairTutorial'));
    await waitFor(() => expect(navigate).toHaveBeenCalled());
  });

  it.each([
    { account: 'staff', email: 'wolf@rox.one', local: false },
    { account: 'local non-staff', email: 'tester@example.com', local: true },
  ])(
    'hides top-right Bypass even for $account accounts',
    async ({ email, local }) => {
      localMode.enabled = local;
      setup({
        world: {
          viewer: {
            id: `macro|${email}`,
            email,
            tutorialComplete: false,
            licensed: false,
          },
        },
      });
      await heading('Создайте рабочее пространство');
      expect(screen.queryByRole('button', { name: 'Пропустить' })).toBeNull();
    }
  );

  it('hides Bypass from non-staff accounts outside local development', async () => {
    setup({ resume: 'team' });
    await heading('Создайте организацию.');
    expect(screen.queryByRole('button', { name: 'Пропустить' })).toBeNull();
  });

  it('paints the resumed step on the first render, without a placeholder in between', () => {
    setup({ resume: 'team' });
    // Synchronous: no effect or timer has run yet.
    expect(screen.queryByRole('status', { name: 'Loading setup' })).toBeNull();
    expect(
      screen.getByRole('heading', { level: 1, name: 'Создайте организацию.' })
    ).toBeTruthy();
  });

  it('ends with routines: AI’s picks marked on by default, drafted ones off, and only the chosen turned on', async () => {
    const { fake, navigate } = setup({
      resume: 'routines',
      world: {
        routineSuggestionsEnabled: true,
        routineSuggestions: {
          status: 'ready',
          suggestions: [
            // Marked on by default, but drafted: never switched on.
            draftedSuggestion('digest', 'Supplier digest'),
            catalogSuggestion('sort', 'inbox', {
              onByDefault: true,
              reason: 'You get a lot of newsletters.',
            }),
            catalogSuggestion('triage', 'triage', { onByDefault: true }),
            // A third marked on by default is past the cap of two.
            catalogSuggestion('brief', 'brief', { onByDefault: true }),
            catalogSuggestion('updates', 'updates', { from: 'macro' }),
          ],
        },
      },
    });
    await heading('Поставьте рутину на автопилот.');
    expect(
      screen.getByText('For you · You get a lot of newsletters.')
    ).toBeTruthy();
    expect(screen.getByText('Шаблон от Rox')).toBeTruthy();
    const toggle = (name: string) =>
      screen.getByRole('switch', { name: `Turn on ${name}` });
    expect(toggle('Sort my inbox')).toHaveProperty('checked', true);
    expect(toggle('Triage new tasks')).toHaveProperty('checked', true);
    expect(toggle('Morning brief')).toHaveProperty('checked', false);
    expect(toggle('Supplier digest')).toHaveProperty('checked', false);
    expect(toggle('Share updates')).toHaveProperty('checked', false);
    fireEvent.click(toggle('Triage new tasks'));
    fireEvent.click(toggle('Supplier digest'));
    click('Включить 2 рутины');
    await waitFor(() => expect(navigate).toHaveBeenCalledWith('/home'));
    expect(fake.world.routinesCreated).toEqual(['digest', 'sort']);
    expect(fake.calls()).toContain('completeOnboarding');
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_routines',
      data: {
        suggested: 5,
        recommended: 2,
        enabled: 2,
        recommended_kept: 1,
        for_you_enabled: 2,
      },
    });
  });

  it('streams AI’s suggestions in, fills only surfaces still empty after the wait, and tops up once AI is done', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      // The server always fills each surface with Rox's templates.
      const emailTemplate = catalogSuggestion('updates', 'updates', {
        from: 'macro',
        surface: 'email',
      });
      const tasksTemplate = catalogSuggestion('triage', 'triage', {
        from: 'macro',
        surface: 'tasks',
      });
      const sort = catalogSuggestion('sort', 'inbox', {
        reason: 'Busy inbox.',
        surface: 'email',
      });
      const stuck = catalogSuggestion('stuck', 'stuck', {
        reason: 'Tasks pile up.',
        surface: 'tasks',
      });
      const answer =
        (status: 'generating' | 'ready', ...suggestions: RoutineSuggestion[]) =>
        (draft: FakeOnboardingWorld) => {
          draft.routineSuggestions = { status, suggestions };
        };
      const { fake } = setup({
        resume: 'routines',
        world: {
          routineSuggestionsEnabled: true,
          routineSuggestions: {
            status: 'generating',
            suggestions: [emailTemplate, tasksTemplate],
          },
        },
      });
      await heading('Поставьте рутину на автопилот.');
      // Templates wait while AI is suggesting.
      expect(screen.queryByText('Share updates')).toBeNull();
      expect(screen.queryByText('Triage new tasks')).toBeNull();
      expect(
        screen.getByText(/Изучаем ваше рабочее пространство/)
      ).toBeTruthy();

      fake.update(answer('generating', sort, emailTemplate, tasksTemplate));
      await screen.findByText('Sort my inbox');
      expect(screen.getByText('Ищем ещё рутины для вас…')).toBeTruthy();
      expect(screen.queryByText('Share updates')).toBeNull();

      // The wait runs out: only Tasks, still empty, fills with templates.
      await vi.advanceTimersByTimeAsync(30_000);
      await screen.findByText('Triage new tasks');
      expect(screen.queryByText('Share updates')).toBeNull();
      expect(screen.getByText('Ищем ещё рутины для вас…')).toBeTruthy();
      expect(fake.events()).toContainEqual({
        event: 'onboarding_v4_routines_shown',
        data: expect.objectContaining({
          shown: 2,
          for_you: 1,
          fallback: false,
          waited_out: true,
          status: 'generating',
        }),
      });

      // AI keeps landing; the filled templates stay.
      fake.update(
        answer('generating', sort, emailTemplate, stuck, tasksTemplate)
      );
      await screen.findByText('Chase stuck tasks');
      expect(screen.getByText('Triage new tasks')).toBeTruthy();
      expect(screen.queryByText('Share updates')).toBeNull();

      // AI is done: every surface tops up with its templates.
      fake.update(answer('ready', sort, emailTemplate, stuck, tasksTemplate));
      await screen.findByText('Share updates');
      expect(screen.queryByText('Ищем ещё рутины для вас…')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('tops up with templates as soon as AI finishes, before the wait is over', async () => {
    const { fake } = setup({
      resume: 'routines',
      world: {
        routineSuggestionsEnabled: true,
        routineSuggestions: {
          status: 'generating',
          suggestions: [
            catalogSuggestion('updates', 'updates', { from: 'macro' }),
          ],
        },
      },
    });
    await heading('Поставьте рутину на автопилот.');
    expect(screen.queryByText('Share updates')).toBeNull();
    fake.update((draft) => {
      draft.routineSuggestions = {
        status: 'ready',
        suggestions: [
          catalogSuggestion('sort', 'inbox', { reason: 'Busy inbox.' }),
          catalogSuggestion('updates', 'updates', { from: 'macro' }),
        ],
      };
    });
    await screen.findByText('Share updates');
    expect(screen.getByText('Sort my inbox')).toBeTruthy();
    expect(fake.events()).toContainEqual({
      event: 'onboarding_v4_routines_shown',
      data: expect.objectContaining({
        shown: 2,
        for_you: 1,
        waited_out: false,
        status: 'ready',
      }),
    });
  });

  it('falls back to Rox’s templates when AI gave none in time', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { fake } = setup({
        resume: 'routines',
        world: {
          routineSuggestionsEnabled: true,
          routineSuggestions: {
            status: 'generating',
            suggestions: [
              catalogSuggestion('updates', 'updates', { from: 'macro' }),
              catalogSuggestion('triage', 'triage', {
                from: 'macro',
                surface: 'tasks',
              }),
            ],
          },
        },
      });
      await heading('Поставьте рутину на автопилот.');
      expect(screen.queryByText('Share updates')).toBeNull();
      await vi.advanceTimersByTimeAsync(30_000);
      await screen.findByText('Share updates');
      expect(screen.getByText('Triage new tasks')).toBeTruthy();
      expect(fake.events()).toContainEqual({
        event: 'onboarding_v4_routines_shown',
        data: expect.objectContaining({
          for_you: 0,
          fallback: true,
          first_suggestion_ms: null,
        }),
      });
    } finally {
      vi.useRealTimers();
    }
  });

  it('shows templates at once without an inbox', async () => {
    setup({
      resume: 'routines',
      world: {
        routineSuggestionsEnabled: true,
        routineSuggestions: {
          status: 'none',
          suggestions: [
            catalogSuggestion('updates', 'updates', { from: 'macro' }),
          ],
        },
      },
    });
    await heading('Поставьте рутину на автопилот.');
    expect(screen.getByText('Share updates')).toBeTruthy();
    expect(screen.getByText('Шаблон от Rox')).toBeTruthy();
  });

  it('keeps a routine that failed to turn on and retries only it', async () => {
    const { fake, navigate } = setup({
      resume: 'routines',
      world: {
        routineSuggestionsEnabled: true,
        routineCreateFailures: ['triage'],
        routineSuggestions: {
          status: 'ready',
          suggestions: [
            catalogSuggestion('sort', 'inbox', { onByDefault: true }),
            catalogSuggestion('triage', 'triage', { onByDefault: true }),
          ],
        },
      },
    });
    await heading('Поставьте рутину на автопилот.');
    click('Включить 2 рутины');
    await screen.findByText(
      'Couldn’t turn this on. Try again, or leave it off.'
    );
    expect(navigate).not.toHaveBeenCalled();
    fake.update((draft) => {
      draft.routineCreateFailures = [];
    });
    await screen.findByRole('button', { name: 'Включить 2 рутины' });
    click('Включить 2 рутины');
    await waitFor(() => expect(navigate).toHaveBeenCalled());
    expect(
      fake.calls().filter((call) => call.startsWith('createRoutine:'))
    ).toEqual([
      'createRoutine:sort:Sort my inbox',
      'createRoutine:triage:Triage new tasks',
      'createRoutine:triage:Triage new tasks',
    ]);
  });

  it('creates a routine under the name the person gave it', async () => {
    const { fake, navigate } = setup({
      resume: 'routines',
      world: {
        routineSuggestionsEnabled: true,
        routineSuggestions: {
          status: 'ready',
          suggestions: [
            catalogSuggestion('sort', 'inbox', { onByDefault: true }),
          ],
        },
      },
    });
    await heading('Поставьте рутину на автопилот.');
    fireEvent.click(screen.getByRole('button', { name: /Sort my inbox/ }));
    const name = screen.getByRole('textbox', { name: 'Name' });
    fireEvent.input(name, { target: { value: 'Label my mail' } });
    click('Включить 1 рутину');
    await waitFor(() => expect(navigate).toHaveBeenCalled());
    expect(fake.calls()).toContain('createRoutine:sort:Label my mail');
  });

  it('moves to routines after tools when suggestions are on, then finishes free once', async () => {
    const { fake, navigate } = setup({
      resume: 'tools',
      world: { routineSuggestionsEnabled: true, teams: [ACME] },
    });
    await heading('Подключите инструменты.');
    click('Продолжить');
    await heading('Поставьте рутину на автопилот.');
    expect(fake.calls()).not.toContain('completeOnboarding');
    // Routines is the final screen: no going back.
    expect(
      screen.queryByRole('button', { name: 'Вернуться на предыдущий шаг' })
    ).toBeNull();
    click('Продолжить в рабочее пространство');
    await waitFor(() => expect(navigate).toHaveBeenCalledWith('/home'));
    expect(
      fake.calls().filter((call) => call === 'completeOnboarding')
    ).toHaveLength(1);
    expect(fake.events()).toContainEqual(
      expect.objectContaining({
        event: 'onboarding_v4_completed',
        data: expect.objectContaining({ plan: 'free' }),
      })
    );
  });

  it('starts the first generation once, as soon as an inbox is connected', async () => {
    const { fake } = setup({
      resume: 'tools',
      world: { routineSuggestionsEnabled: true },
    });
    await heading('Подключите инструменты.');
    expect(fake.calls()).not.toContain('startSuggestionGeneration');
    fake.update((draft) => {
      draft.emailAccounts = [inbox('work@example.com')];
    });
    await waitFor(() =>
      expect(fake.calls()).toContain('startSuggestionGeneration')
    );
    fake.update((draft) => {
      draft.emailAccounts = [
        inbox('work@example.com'),
        inbox('home@example.com'),
      ];
    });
    await Promise.resolve();
    expect(
      fake.calls().filter((call) => call === 'startSuggestionGeneration')
    ).toHaveLength(1);
  });

  it('starts the first generation with only the person’s suggestions on, without a routines step', async () => {
    const { fake } = setup({
      resume: 'tools',
      world: { suggestionsEnabled: true },
    });
    await heading('Подключите инструменты.');
    expect(fake.calls()).not.toContain('startSuggestionGeneration');
    fake.update((draft) => {
      draft.emailAccounts = [inbox('work@example.com')];
    });
    await waitFor(() =>
      expect(fake.calls()).toContain('startSuggestionGeneration')
    );
  });

  it('never starts suggesting where suggestions are off', async () => {
    const { fake } = setup({
      resume: 'tools',
      world: {
        emailAccounts: [inbox('work@example.com')],
      },
    });
    await heading('Подключите инструменты.');
    expect(fake.calls()).not.toContain('startSuggestionGeneration');
  });
});

describe('after a Microsoft sign-up', () => {
  const connects = (calls: readonly string[]) =>
    calls.filter((call) => call.startsWith('connectInbox'));

  it('continues once into Outlook consent when the user may connect Outlook', async () => {
    saveSignupDraft({
      step: 'work',
      authenticating: true,
      provider: 'microsoft',
    });
    const { fake } = setup({ world: { outlookAvailable: true } });
    await heading(/Продолжите с рабочей/);
    await waitFor(() =>
      expect(connects(fake.calls())).toEqual(['connectInbox:microsoft'])
    );
    expect(await screen.findByText('Рабочая почта подключена')).toBeTruthy();
  });

  it('stays on the work step with Skip when Outlook is not available', async () => {
    saveSignupDraft({
      step: 'work',
      authenticating: true,
      provider: 'microsoft',
    });
    const { fake } = setup({ world: { outlookAvailable: false } });
    await heading(/Подключите рабочую/);
    expect(connects(fake.calls())).toEqual([]);
    expect(
      screen.queryByRole('button', { name: 'Импортировать из Microsoft' })
    ).toBeNull();
    expect(
      screen.getByRole('button', { name: 'Пропустить пока' })
    ).toBeTruthy();
  });

  it.each([
    ['Импортировать рабочую почту', 'google'],
    ['Импортировать из Microsoft', 'microsoft'],
  ])(
    'keeps %s independent of an extra IMAP suggestion',
    async (label, provider) => {
      const { fake } = setup({
        resume: 'work',
        world: { imapSuggestion: 'ada@example.com', outlookAvailable: true },
      });
      await heading('Подключите рабочую почту.');
      click(label);
      await waitFor(() =>
        expect(connects(fake.calls())).toEqual([`connectInbox:${provider}`])
      );
    }
  );

  it('starts Google directly when IMAP is extra and Microsoft is unavailable', async () => {
    const { fake } = setup({
      resume: 'work',
      world: { imapSuggestion: 'ada@example.com', outlookAvailable: false },
    });
    await heading('Подключите рабочую почту.');
    click('Импортировать рабочую почту');
    await waitFor(() =>
      expect(connects(fake.calls())).toEqual(['connectInbox:google'])
    );
  });

  it('opens IMAP enrollment from the suggested sign-in address without claiming calendar access', async () => {
    const { fake } = setup({
      resume: 'work',
      world: { imapSuggestion: 'ada@example.com', outlookAvailable: true },
    });
    await heading('Подключите рабочую почту.');
    expect(
      screen.getByRole('button', { name: 'Импортировать рабочую почту' })
    ).toBeTruthy();
    expect(
      screen.getByRole('button', { name: 'Импортировать из Microsoft' })
    ).toBeTruthy();
    expect(screen.queryByText(/Пароль хранится в Google/)).toBeNull();
    expect(
      screen.getByRole('button', { name: 'Использовать другой аккаунт' })
    ).toBeTruthy();
    click('Подключить ada@example.com');
    await waitFor(() =>
      expect(connects(fake.calls())).toEqual(['connectInbox:imap'])
    );
    expect(fake.connectInboxCalls()).toEqual([
      { provider: 'imap', emailAddress: 'ada@example.com' },
    ]);
  });

  it('leaves a Google sign-up to choose, with both providers offered', async () => {
    saveSignupDraft({ step: 'work', authenticating: true, provider: 'google' });
    const { fake } = setup({ world: { outlookAvailable: true } });
    await heading(/Продолжите с рабочей/);
    expect(connects(fake.calls())).toEqual([]);
    click('Импортировать из Microsoft');
    expect(connects(fake.calls())).toEqual(['connectInbox:microsoft']);
  });
});

describe('after an email-code sign-up', () => {
  const connects = (calls: readonly string[]) =>
    calls.filter((call) => call.startsWith('connectInbox'));

  it('resumes at work, applies accent, and chains once into prefilled IMAP setup', async () => {
    saveSignupDraft({ step: 'work', accent: '#f77d67', authenticating: false });
    recordEmailCodeSignup({ resumeAtWork: true });
    const { fake } = setup({
      world: { imapSuggestion: 'ada@example.org', outlookAvailable: true },
    });
    await waitFor(() =>
      expect(fake.connectInboxCalls()).toEqual([
        { provider: 'imap', emailAddress: 'ada@example.org' },
      ])
    );
    expect(screen.getByText('Рабочая почта подключена')).toBeTruthy();
    expect(screen.getByText('ada@example.org')).toBeTruthy();
    expect(fake.world.accent).toBe('#f77d67');
  });

  it('starts at welcome after /login email-code and chains into IMAP once the user reaches work', async () => {
    recordEmailCodeSignup({ resumeAtWork: false });
    const { fake } = setup({
      world: { imapSuggestion: 'ada@example.net', outlookAvailable: true },
    });
    await heading('Создайте рабочее пространство');
    expect(connects(fake.calls())).toEqual([]);
    click('Начать');

    await waitFor(() =>
      expect(fake.connectInboxCalls()).toEqual([
        { provider: 'imap', emailAddress: 'ada@example.net' },
      ])
    );
    expect(screen.getByText('Рабочая почта подключена')).toBeTruthy();
    expect(screen.getByText('ada@example.net')).toBeTruthy();
  });

  it('keeps Skip working after cancelling IMAP setup and does not re-chain on Back then Forward', async () => {
    saveSignupDraft({ step: 'work', authenticating: false });
    recordEmailCodeSignup({ resumeAtWork: true });
    const { fake } = setup({
      world: { imapSuggestion: 'ada@example.net' },
      // Simulate cancelling the IMAP modal without connecting an inbox.
      roundTrip: async () => {},
    });
    await heading('Подключите рабочую почту.');
    await waitFor(() =>
      expect(fake.connectInboxCalls()).toEqual([
        { provider: 'imap', emailAddress: 'ada@example.net' },
      ])
    );
    expect(screen.getByText('Подключение по IMAP')).toBeTruthy();

    click('Вернуться на предыдущий шаг');
    await heading('Создайте рабочее пространство');
    click('Начать');
    await heading('Подключите рабочую почту.');
    expect(fake.connectInboxCalls()).toHaveLength(1);

    click('Пропустить пока');
    await heading('Подключите инструменты.');
  });

  it('does not chain when a delayed IMAP suggestion arrives after Skip or on returning to work', async () => {
    saveSignupDraft({ step: 'work', authenticating: false });
    recordEmailCodeSignup({ resumeAtWork: true });
    const { fake } = setup({
      world: { imapSuggestion: undefined },
      roundTrip: async () => {},
    });
    await heading(/Подключите рабочую/);
    click('Пропустить пока');
    // Simulate GET /email/links/suggestion resolving right after Skip.
    fake.update((draft) => {
      draft.imapSuggestion = 'ada@example.org';
    });
    await heading('Подключите инструменты.');
    expect(fake.connectInboxCalls()).toEqual([]);

    // Navigating back to work after skipping must not surprise-open IMAP.
    click('Вернуться на предыдущий шаг');
    await heading(/Добавьте личную/);
    click('Вернуться на предыдущий шаг');
    await heading('Подключите рабочую почту.');
    expect(fake.connectInboxCalls()).toEqual([]);
  });

  it('does not show Opening Google while Use a different account is pending', async () => {
    const pending = Promise.withResolvers<void>();
    setup({
      resume: 'work',
      world: { imapSuggestion: 'ada@example.org', outlookAvailable: true },
      roundTrip: () => pending.promise,
    });
    await heading('Подключите рабочую почту.');
    click('Использовать другой аккаунт');
    expect(
      screen.getByRole('button', { name: 'Импортировать рабочую почту' })
    ).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: 'Открываем Google…' })
    ).toBeNull();
    pending.resolve();
  });

  it('does not auto-chain when an email-code user already has a connected inbox', async () => {
    saveSignupDraft({ step: 'work', authenticating: false });
    recordEmailCodeSignup({ resumeAtWork: true });
    const { fake } = setup({
      world: {
        imapSuggestion: 'ada@example.org',
        emailAccounts: [inbox('ada@example.org')],
      },
    });
    await heading(/Подключите рабочую/);
    expect(screen.getByText('Рабочая почта подключена')).toBeTruthy();
    expect(fake.connectInboxCalls()).toEqual([]);
  });

  it('does not chain into IMAP when the sign-in address has no IMAP suggestion', async () => {
    saveSignupDraft({ step: 'work', authenticating: false });
    recordEmailCodeSignup({ resumeAtWork: true });
    const { fake } = setup({
      world: { imapSuggestion: undefined, outlookAvailable: true },
    });
    await heading(/Продолжите с рабочей/);
    expect(connects(fake.calls())).toEqual([]);
    expect(
      screen.getByRole('button', { name: 'Пропустить пока' })
    ).toBeTruthy();
  });
});
