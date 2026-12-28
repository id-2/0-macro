import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  expect,
  it,
  vi,
} from 'vitest';
import { Billing } from './Billing';
import { BillingSettingsView } from './components/billing-settings-view';
import { getBillingState } from './core/billing-state';

beforeAll(() => setInterfaceLanguage('en'));
afterAll(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

const mocks = vi.hoisted(() => ({
  teamReady: true,
  eligibility: {
    isSuccess: true,
    isPending: false,
    isError: false,
    data: { eligible: false, existingSubscription: false },
    refetch: vi.fn(),
  },
  checkout: vi.fn(() => new Promise<string>(() => {})),
}));
vi.mock('@app/lib/analytics/analytics-context', () => ({
  useAnalytics: () => ({ track: vi.fn() }),
}));
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => ({ enabled: false }),
}));
vi.mock('@core/auth', () => ({ useHasPaidAccess: () => () => false }));
vi.mock('@core/constant/featureFlags', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@core/constant/featureFlags')>()),
  LOCAL_ONLY: false,
}));
vi.mock('@queries/computers/computers', () => ({
  useRoxComputersRollout: () => () => ({ enabled: false, loading: false }),
}));
vi.mock('@core/context/user', () => ({
  usePermissions: () => () => ['write:stripe_subscription'],
  useUserId: () => () => 'macro|returning@example.com',
  useLicenseStatus: () => () => 'inactive',
}));
vi.mock('@queries/team/teams', () => ({
  useCurrentTeamQuery: () => ({
    isSuccess: mocks.teamReady,
    isPending: false,
    data: undefined,
  }),
}));
vi.mock('@queries/auth', () => ({
  useAiBillingPlansQuery: () => ({ isSuccess: false, isPending: true }),
  useAiBillingSummaryQuery: () => ({
    isSuccess: true,
    data: { tier: 'free', can_manage_billing: true },
  }),
  useSubscriptionStatusQuery: () => ({ isPending: true }),
  useTrialEligibilityQuery: () => mocks.eligibility,
  useChangePlanMutation: () => ({ isPending: false }),
  useCreateBillingPortalMutation: () => ({ mutateAsync: vi.fn() }),
  useCreateCheckoutSessionMutation: () => ({
    isPending: false,
    mutateAsync: mocks.checkout,
  }),
}));
vi.mock('@core/component/Toast/Toast', () => ({ toast: { failure: vi.fn() } }));

beforeEach(() => {
  mocks.checkout.mockClear();
  mocks.teamReady = true;
  Object.assign(mocks.eligibility, {
    isSuccess: true,
    isPending: false,
    isError: false,
    data: { eligible: false, existingSubscription: false },
  });
});
afterEach(cleanup);

it.each([true, false])(
  'Billing sends the terms it advertises (eligible=%s)',
  (eligible) => {
    mocks.eligibility.data.eligible = eligible;
    render(() => <Billing />);
    expect(screen.queryByText('Free for one month!') !== null).toBe(eligible);
    fireEvent.click(screen.getByRole('button', { name: 'Get Pro' }));
    expect(mocks.checkout).toHaveBeenCalledWith({
      plan: 'premium',
      interval: 'month',
      onboardingTrial: eligible,
    });
  }
);

it.each(['loading', 'error'])(
  'does not sell Pro on unconfirmed terms while eligibility is %s',
  (status) => {
    Object.assign(mocks.eligibility, {
      isSuccess: false,
      isPending: status === 'loading',
      isError: status === 'error',
    });
    render(() => <Billing />);
    expect(screen.queryByText('Free for one month!')).toBeNull();
    const button = screen.getByRole('button', { name: 'Get Pro' });
    expect(button.hasAttribute('disabled')).toBe(true);
    fireEvent.click(button);
    expect(mocks.checkout).not.toHaveBeenCalled();
    if (status === 'error') {
      fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
      expect(mocks.eligibility.refetch).toHaveBeenCalled();
    }
    fireEvent.click(screen.getByRole('button', { name: 'Get Max' }));
    // Business and Max confirm their billing cycle in the modal (annual default).
    expect(mocks.checkout).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByRole('button', { name: 'Continue to checkout' })
    );
    expect(mocks.checkout).toHaveBeenCalledWith({
      plan: 'max',
      interval: 'year',
      onboardingTrial: false,
    });
  }
);

it('buys Business monthly once Billed monthly is chosen in the billing-cycle dialog', () => {
  render(() => <Billing />);
  fireEvent.click(screen.getByRole('button', { name: 'Get Business' }));
  fireEvent.click(screen.getByRole('radio', { name: /Billed monthly/ }));
  fireEvent.click(screen.getByRole('button', { name: 'Continue to checkout' }));
  expect(mocks.checkout).toHaveBeenCalledWith({
    plan: 'business',
    interval: 'month',
    onboardingTrial: false,
  });
});

it('offers no paid plan change until the subscription interval is known', () => {
  render(() => (
    <BillingSettingsView
      state={getBillingState({
        hasPaid: true,
        canManageSubscription: true,
        aiUsageEnabled: true,
        pending: false,
        summary: { tier: 'premium', canManageBilling: true },
      })}
      onManage={() => {}}
      onSelectPlan={() => {}}
    />
  ));
  expect(screen.queryByRole('button', { name: /^Upgrade to/ })).toBeNull();
  expect(screen.queryByRole('button', { name: /^Switch to/ })).toBeNull();
});

it('offers no Pro card to an annual subscription', () => {
  render(() => (
    <BillingSettingsView
      state={getBillingState({
        hasPaid: true,
        canManageSubscription: true,
        aiUsageEnabled: true,
        pending: false,
        summary: { tier: 'business', canManageBilling: true },
        interval: 'year',
      })}
      onManage={() => {}}
      onSelectPlan={() => {}}
    />
  ));
  expect(screen.queryByRole('button', { name: /Pro$/ })).toBeNull();
  expect(screen.getByRole('button', { name: 'Upgrade to Max' })).toBeTruthy();
  expect(screen.getByText('$200 / month')).toBeTruthy();
  expect(screen.getAllByText('billed annually').length).toBeGreaterThan(0);
});

it('shows subscription management rather than replacement plans for a recoverable subscription', () => {
  mocks.eligibility.data.existingSubscription = true;
  render(() => <Billing />);
  expect(screen.getByRole('button', { name: 'Manage' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Get Pro' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Get Max' })).toBeNull();
  expect(mocks.checkout).not.toHaveBeenCalled();
});

it('keeps Max upgrades available after paid access recovers while eligibility data is retained', () => {
  const select = vi.fn();
  render(() => (
    <BillingSettingsView
      state={getBillingState({
        hasPaid: true,
        canManageSubscription: true,
        aiUsageEnabled: true,
        pending: false,
        existingSubscription: true,
        summary: { tier: 'premium', canManageBilling: true },
        interval: 'month',
      })}
      onManage={() => {}}
      onSelectPlan={select}
    />
  ));
  fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Max' }));
  expect(select).toHaveBeenCalledWith('max', 'month');
  fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Business' }));
  expect(select).toHaveBeenCalledWith('business', 'month');
});

it('keeps known subscription management available after a failed eligibility refresh', () => {
  Object.assign(mocks.eligibility, {
    isSuccess: false,
    isPending: false,
    isError: true,
    data: { eligible: false, existingSubscription: true },
  });
  render(() => <Billing />);
  expect(screen.getByRole('button', { name: 'Manage' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Get Pro' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Get Max' })).toBeNull();
});

it('keeps management available when team lookup fails without enabling plan changes', () => {
  mocks.teamReady = false;
  mocks.eligibility.data.existingSubscription = true;
  render(() => <Billing />);
  expect(screen.getByRole('button', { name: 'Manage' })).toBeTruthy();
  expect(screen.getByText(/Use Manage to review/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Get Pro' })).toBeNull();
});

it('does not direct a user without billing permission to a hidden Manage action', () => {
  render(() => (
    <BillingSettingsView
      state={getBillingState({
        hasPaid: false,
        canManageSubscription: false,
        aiUsageEnabled: false,
        pending: false,
        existingSubscription: true,
      })}
      onManage={() => {}}
      onSelectPlan={() => {}}
    />
  ));
  expect(screen.queryByRole('button', { name: 'Manage' })).toBeNull();
  expect(screen.queryByText(/Use Manage to review/)).toBeNull();
});

it('hides a previously confirmed trial after its background refresh fails', () => {
  Object.assign(mocks.eligibility, {
    isSuccess: false,
    isPending: false,
    isError: true,
    data: { eligible: true, existingSubscription: false },
  });
  render(() => <Billing />);
  expect(screen.queryByText('Free for one month!')).toBeNull();
  expect(
    screen.getByRole('button', { name: 'Get Pro' }).hasAttribute('disabled')
  ).toBe(true);
});

it('prices cards from the server catalog, with the full team total', () => {
  render(() => (
    <BillingSettingsView
      state={getBillingState({
        hasPaid: false,
        canManageSubscription: true,
        teamReady: true,
        teamRole: 'owner',
        teamPlans: ['premium', 'premium', 'premium'],
        aiUsageEnabled: true,
        pending: false,
        trialEligible: false,
        summary: { tier: 'free', canManageBilling: true },
        catalog: {
          premium: {
            monthlyCents: 5000,
            includedAiCents: 1000,
            purchasable: true,
          },
          business: {
            monthlyCents: 9000,
            annualPerMonthCents: 7000,
            includedAiCents: 4000,
            purchasable: false,
          },
        },
      })}
      onManage={() => {}}
      onSelectPlan={() => {}}
    />
  ));
  expect(screen.getByText('Team plan')).toBeTruthy();
  expect(screen.getByText('$50 per seat / month')).toBeTruthy();
  expect(screen.getByText('Total $150 a month for 3 seats.')).toBeTruthy();
  expect(
    screen.getByText('Total $2,520 a year for 3 seats, charged once.')
  ).toBeTruthy();
  expect(
    screen.getByText('4x more AI usage than Pro, per seat each month')
  ).toBeTruthy();

  const button = screen.getByRole('button', { name: 'Get Business' });
  expect(button.hasAttribute('disabled')).toBe(true);
  const reason = button.getAttribute('aria-describedby');
  expect(reason && document.getElementById(reason)?.textContent).toBe(
    "This plan can't be bought right now."
  );
});

it('explains missing billing instead of selling a plan checkout would refuse', () => {
  Object.assign(mocks.eligibility, {
    data: {
      eligible: false,
      existingSubscription: false,
      billingAvailable: false,
    },
  });
  render(() => <Billing />);
  expect(
    screen.getByText(/Payment isn’t set up for this account yet/)
  ).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
  for (const name of ['Get Pro', 'Get Business', 'Get Max']) {
    const button = screen.getByRole('button', { name });
    expect(button.hasAttribute('disabled')).toBe(true);
    fireEvent.click(button);
  }
  expect(mocks.checkout).not.toHaveBeenCalled();
});
