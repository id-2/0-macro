import {
  formatPlanPrice,
  type PaidPlanTier,
  planPriceCentsAt,
} from '@app/features/paywall/plans';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { type Accessor, type JSX, Show } from 'solid-js';
import { match } from 'ts-pattern';
import { ContinueButton, SecondaryButton } from '../components/controls';
import {
  type InviteOffer,
  useOnboardingContext,
} from '../context/onboarding-context';
import type { CheckoutReturn, CheckoutTerms } from '../core/checkout';
import { createPlanConfirmation } from '../primitives/plan-confirmation';

/** The host's panel for an invite promotion, shown in place of the trial offer. */
export type InviteOfferSlot = (
  offer: InviteOffer,
  actions: {
    finishing: Accessor<boolean>;
    onClaim: () => void;
    onContinueFree: () => void;
  }
) => JSX.Element;

/** Stripe owns payment details. Verify the webhook-updated license before leaving setup. */
export function PlanStep(props: {
  checkoutReturn: CheckoutReturn | undefined;
  finishing: boolean;
  onStartCheckout: (tier: PaidPlanTier, terms: CheckoutTerms) => void;
  onPremiumPaid: (tier: PaidPlanTier) => Promise<void>;
  onContinueFree: () => void;
  renderInviteOffer: InviteOfferSlot;
}) {
  const context = useOnboardingContext();
  const plan = createPlanConfirmation(context, {
    checkoutReturn: props.checkoutReturn,
    onConfirmed: props.onPremiumPaid,
  });
  const offer = context.createInviteOffer();
  const trial = context.createTrialEligibility();
  const trialEligible = () => {
    const eligibility = trial.eligibility();
    return eligibility.t === 'ready' && eligibility.value;
  };
  const price = () => formatPlanPrice(planPriceCentsAt('premium', 'month'));
  // An invite's free months beat the trial, which would replace them.
  const inviteOffer = () => {
    const state = offer();
    return trial.eligibility().t === 'ready' &&
      !trial.existingSubscription() &&
      trial.billingAvailable() &&
      plan.state().t === 'offer' &&
      state.t === 'ready'
      ? state.value
      : null;
  };

  const subscriptionOffer = () => (
    <section class="mx-auto flex w-full max-w-lg flex-col py-2 sm:py-4">
      <header class="text-center">
        <h1
          tabindex="-1"
          class="font-[Roboto_Slab_Variable] text-[clamp(1.75rem,8vw,3rem)] font-[315] leading-[1.12] tracking-tight outline-none text-balance"
        >
          {plan.state().t === 'offer'
            ? trial.existingSubscription()
              ? t('onboardingPlans.manageTitle')
              : trialEligible()
                ? t('onboardingPlans.trialTitle')
                : t('onboardingPlans.proTitle')
            : t('onboardingPlans.readyTitle')}
        </h1>
        <p class="mx-auto mt-6 max-w-[400px] text-sm leading-6 text-ink-muted text-balance sm:text-[15px]">
          {plan.state().t === 'offer'
            ? trial.existingSubscription()
              ? t('onboardingPlans.manageBody')
              : trialEligible()
                ? t('onboardingPlans.trialBody', { price: price() })
                : t('onboardingPlans.proBody', { price: price() })
            : t('onboardingPlans.confirmingBody')}
        </p>
      </header>
      <Show
        when={(() => {
          const state = plan.state();
          return state.t === 'continue' && state.stillWaiting;
        })()}
      >
        <p role="alert" class="mt-8 text-center text-sm text-ink-muted">
          {t('onboardingPlans.stillWaiting')}
        </p>
      </Show>
      <div class="mt-9">
        <ContinueButton
          label={match(plan.state())
            .with({ t: 'confirming' }, () => t('onboardingPlans.confirming'))
            .otherwise((state) =>
              props.finishing
                ? t('onboardingPlans.opening')
                : state.t === 'continue'
                  ? t('onboardingPlans.continueToWorkspace')
                  : trial.existingSubscription()
                    ? t('onboardingPlans.manage')
                    : trial.eligibility().t === 'loading'
                      ? t('onboardingPlans.loadingOffer')
                      : trialEligible()
                        ? t('onboardingPlans.startTrial')
                        : t('onboardingPlans.getPro')
            )}
          // Free is always an exit from the offer, including when the lookup
          // fails or an invite is still loading: Pro must never be the only way
          // into the workspace.
          secondary={
            <Show
              when={plan.state().t === 'offer' && !trial.existingSubscription()}
            >
              <SecondaryButton
                label={t('onboardingPlans.continueWith', { plan: 'Free' })}
                disabled={props.finishing || trial.managing()}
                onClick={props.onContinueFree}
              />
            </Show>
          }
          // Until the invite lookup settles, starting a trial could skip it.
          disabled={
            plan.state().t === 'confirming' ||
            props.finishing ||
            trial.managing() ||
            (plan.state().t === 'offer' &&
              !trial.existingSubscription() &&
              (offer().t === 'loading' ||
                trial.eligibility().t !== 'ready' ||
                !trial.billingAvailable()))
          }
          onClick={() => {
            if (plan.state().t !== 'offer') {
              fireAndForget(plan.confirm(), 'onboarding');
            } else if (trial.existingSubscription()) {
              fireAndForget(trial.manage(), 'onboarding');
            } else {
              props.onStartCheckout(
                'premium',
                trialEligible() ? 'trial' : 'standard'
              );
            }
          }}
        />
      </div>
      <Show when={plan.state().t === 'offer' && !trial.existingSubscription()}>
        <p class="mx-auto mt-3 max-w-52 text-center text-xs leading-5 text-ink-extra-muted">
          <span class="block">
            {t('onboardingPlans.priceMonthly', { price: price() })}
          </span>
          <span class="block">
            {trialEligible()
              ? t('onboardingPlans.afterTrial')
              : t('onboardingPlans.cancelAnytime')}
          </span>
        </p>
      </Show>
      <Show
        when={
          plan.state().t === 'offer' &&
          !trial.existingSubscription() &&
          trial.eligibility().t === 'error'
        }
      >
        <div role="alert" class="mt-4 text-center text-sm text-ink-muted">
          <p>{t('onboardingPlans.offerFailed')}</p>
          <p>{t('onboardingPlans.offerFailedHint')}</p>
          <Button variant="ghost" size="sm" onClick={trial.retry}>
            {t('onboardingPlans.tryAgain')}
          </Button>
        </div>
      </Show>
      <Show when={plan.state().t === 'offer' && !trial.billingAvailable()}>
        <p role="status" class="mt-4 text-center text-sm text-ink-muted">
          {t('onboardingPlans.noBilling')}
        </p>
      </Show>
    </section>
  );

  return (
    <Show when={inviteOffer()} keyed fallback={subscriptionOffer()}>
      {(invite) =>
        props.renderInviteOffer(invite, {
          finishing: () => props.finishing,
          onClaim: () => props.onStartCheckout('premium', 'invite-offer'),
          onContinueFree: props.onContinueFree,
        })
      }
    </Show>
  );
}
