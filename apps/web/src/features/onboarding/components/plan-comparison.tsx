import { BillingCycleDialog } from '@app/features/paywall/components/billing-cycle-dialog';
import {
  formatPlanPrice,
  type PaidPlanTier,
  PLANS,
  toPlanCatalog,
} from '@app/features/paywall/plans';
import { t } from '@app/lib/i18n';
import type {
  AiPlanCatalog,
  AiPlanCatalogEntry,
} from '@service-auth/ai-billing-types';
import type { BillingInterval } from '@service-auth/generated/schemas/billingInterval';
import { createSignal, For, Show } from 'solid-js';
import type { Loadable } from '../context/onboarding-context';
import { planComparison } from '../core/plan-comparison';

export function PlanComparison(props: {
  catalog: Loadable<AiPlanCatalog>;
  disabled: boolean;
  trialEligible: boolean;
  existingSubscription: boolean;
  /** False when the account cannot buy yet; paid plans stay off. */
  billingAvailable: boolean;
  onRetry: () => void;
  onContinueFree: () => void;
  onBackToPro: () => void;
  onStartPlan: (plan: PaidPlanTier, interval: BillingInterval) => void;
}) {
  const entries = () => {
    const state = props.catalog;
    return state.t === 'ready' ? state.value.plans : [];
  };
  const [cyclePlan, setCyclePlan] = createSignal<PaidPlanTier | null>(null);
  const selectedEntry = () => {
    const plan = cyclePlan();
    return plan ? entries().find((item) => item.tier === plan) : undefined;
  };
  const annual = (entry: AiPlanCatalogEntry | undefined) =>
    entry?.annual_price_per_month_cents ?? undefined;
  const price = (entry: AiPlanCatalogEntry | undefined) =>
    annual(entry) ?? entry?.monthly_price_cents;
  return (
    <section class="mx-auto w-full max-w-5xl px-6 pb-20 pt-20 font-[Inter_Variable] text-sm leading-7 text-ink-muted sm:pb-28 sm:pt-24 sm:text-[15px]">
      <div class="mb-10 h-px w-12 bg-edge" aria-hidden="true" />
      <p class="mb-4 text-xs text-ink-extra-muted">
        {t('onboardingPlans.names')}
      </p>
      <h2
        tabindex="-1"
        class="mb-7 text-2xl font-medium leading-8 tracking-tight text-ink outline-none sm:text-[28px] sm:leading-9"
      >
        {t('onboardingPlans.choose')}
      </h2>
      <p class="max-w-[45rem]">{t('onboardingPlans.intro')}</p>
      <Show when={props.catalog.t === 'error'}>
        <p role="alert" class="mt-5">
          {t('onboardingPlans.pricesFailed')}{' '}
          <button type="button" class="underline" onClick={props.onRetry}>
            {t('onboardingPlans.tryAgain')}
          </button>
        </p>
      </Show>
      {/* Phones scroll the whole table sideways instead of squeezing four plans into the screen. */}
      <div class="-mx-6 mt-10 overflow-x-auto overscroll-x-contain sm:mx-0 sm:overflow-visible">
        <table class="w-full min-w-[45.5rem] table-fixed border-collapse text-left text-xs leading-5 sm:min-w-0 sm:text-sm sm:leading-6">
          <caption class="sr-only">{t('onboardingPlans.caption')}</caption>
          <thead>
            <tr class="border-b border-edge">
              <th
                scope="col"
                class="w-[9.5rem] pb-5 pl-6 pr-2 align-top font-medium text-ink sm:w-[24%] sm:pl-0 sm:pr-4"
              >
                {t('onboardingPlans.whatsIncluded')}
              </th>
              <For each={PLANS}>
                {(plan) => {
                  const entry = () =>
                    entries().find((item) => item.tier === plan.tier);
                  return (
                    <th
                      scope="col"
                      class="w-[19%] pb-5 pr-2 align-top font-medium text-ink last:pr-6 sm:pr-4 sm:last:pr-0"
                    >
                      {plan.name}
                      <span class="mt-1.5 block text-xs font-normal leading-5 text-ink-muted [overflow-wrap:anywhere]">
                        {plan.tier === 'free' ? (
                          '$0'
                        ) : (
                          <>
                            <Show
                              when={
                                plan.tier === 'premium' && props.trialEligible
                              }
                            >
                              {t('onboardingPlans.trialThen')}{' '}
                            </Show>
                            <span class="block whitespace-nowrap">
                              {formatPlanPrice(price(entry())) ?? '—'}
                              <span title={t('onboardingPlans.perUserMonth')}>
                                {t('onboardingPlans.perUserMonthShort')}
                              </span>
                            </span>
                            <Show when={typeof annual(entry()) === 'number'}>
                              <span class="block">
                                {t('onboardingPlans.billedAnnually')}
                              </span>
                              <Show
                                when={
                                  typeof entry()?.monthly_price_cents ===
                                  'number'
                                }
                              >
                                <span class="block text-ink-extra-muted">
                                  {t('onboardingPlans.monthlyPrice', {
                                    price:
                                      formatPlanPrice(
                                        entry()?.monthly_price_cents
                                      ) ?? '',
                                  })}
                                </span>
                              </Show>
                            </Show>
                          </>
                        )}
                      </span>
                    </th>
                  );
                }}
              </For>
            </tr>
          </thead>
          <tbody>
            <For each={planComparison(toPlanCatalog(entries()))}>
              {(row) => (
                <tr class="border-b border-edge-muted last:border-b-0">
                  <th
                    scope="row"
                    class="py-4 pl-6 pr-2 align-top font-normal sm:py-5 sm:pl-0 sm:pr-4"
                  >
                    {row.feature}
                  </th>
                  <For each={PLANS}>
                    {(plan) => (
                      <td class="py-4 pr-2 align-top last:pr-6 sm:py-5 sm:pr-4 sm:last:pr-0">
                        {row.values[plan.tier]}
                      </td>
                    )}
                  </For>
                </tr>
              )}
            </For>
          </tbody>
          <tfoot>
            <tr>
              <td />
              <For each={PLANS}>
                {(plan) => (
                  <td class="pt-6 pr-2 align-top last:pr-6 sm:pr-4 sm:last:pr-0">
                    <button
                      type="button"
                      disabled={
                        props.disabled ||
                        (plan.tier !== 'free' &&
                          (props.existingSubscription ||
                            !props.billingAvailable)) ||
                        ((plan.tier === 'business' || plan.tier === 'max') &&
                          !entries().find((item) => item.tier === plan.tier)
                            ?.purchasable)
                      }
                      onClick={() => {
                        if (plan.tier === 'free') return props.onContinueFree();
                        if (plan.tier === 'premium') return props.onBackToPro();
                        const entry = entries().find(
                          (item) => item.tier === plan.tier
                        );
                        if (typeof annual(entry) === 'number') {
                          setCyclePlan(plan.tier);
                          return;
                        }
                        props.onStartPlan(plan.tier, 'month');
                      }}
                      class="flex min-h-10 w-full items-center justify-center rounded-full border border-edge px-2 py-2 text-center text-[11px] font-medium leading-4 text-ink-muted hover:border-ink-muted hover:text-ink disabled:opacity-50 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ink sm:px-3"
                    >
                      {/* One inline box: as separate flex items the label lost its space and wrapped apart. */}
                      <span class="max-sm:whitespace-nowrap lg:whitespace-nowrap">
                        {t('onboardingPlans.continueWith', { plan: plan.name })}
                      </span>
                    </button>
                  </td>
                )}
              </For>
            </tr>
          </tfoot>
        </table>
      </div>
      <BillingCycleDialog
        plan={cyclePlan()}
        perSeat
        pending={props.disabled}
        monthlyPriceCents={selectedEntry()?.monthly_price_cents}
        annualPricePerMonthCents={
          selectedEntry()?.annual_price_per_month_cents ?? undefined
        }
        onClose={() => setCyclePlan(null)}
        onConfirm={(plan, chosen) => {
          setCyclePlan(null);
          props.onStartPlan(plan, chosen);
        }}
      />
    </section>
  );
}
