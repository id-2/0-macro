import {
  formatPlanPrice,
  isUpgrade,
  type PaidPlanTier,
  PLAN_BY_TIER,
  type PlanCatalog,
  type PlanTier,
  planBenefits,
  planPriceCentsAt,
} from '@app/features/paywall/plans';
import { t } from '@app/lib/i18n';
import CheckIcon from '@phosphor-fill/check-fat-fill.svg';
import type { BillingInterval } from '@service-auth/generated/schemas/billingInterval';
import { Button } from '@ui';
import { createUniqueId, For, Match, Show, Switch } from 'solid-js';
import type { BillingState } from '../core/billing-state';
import { SettingsCard } from '../primitives';

export const PlanFeatures = (props: {
  tier: PlanTier;
  aiUsageEnabled: boolean;
  catalog?: PlanCatalog;
}) => {
  return (
    <For each={planBenefits(props.tier, props.aiUsageEnabled, props.catalog)}>
      {(label) => (
        <li class="flex items-start gap-2">
          <CheckIcon
            aria-hidden="true"
            class="mt-0.5 size-3 shrink-0 text-success"
          />
          <span class="text-ink-muted text-xs">{label}</span>
        </li>
      )}
    </For>
  );
};

type CardState = Pick<
  BillingState,
  | 'hasPaid'
  | 'tier'
  | 'teamRole'
  | 'teamPlans'
  | 'aiUsageEnabled'
  | 'pending'
  | 'trialEligible'
  | 'billingAvailable'
  | 'catalog'
>;

const PlanPrice = (props: {
  tier: PaidPlanTier;
  interval: BillingInterval;
  state: CardState;
}) => {
  const cents = (interval: BillingInterval) =>
    planPriceCentsAt(props.tier, interval, props.state.catalog);
  const annual = () => props.interval === 'year';
  const price = () => {
    const amount = formatPlanPrice(cents(props.interval));
    return props.state.teamRole
      ? t('settingsPlans.perSeatMonth', { price: amount })
      : t('settingsPlans.perMonth', { price: amount });
  };
  /** What a first purchase costs in full: every seat, for the whole period. */
  const total = () => {
    if (props.state.hasPaid) return;
    const seats = props.state.teamRole ? props.state.teamPlans?.length : 1;
    if (!seats) return;
    const amount = formatPlanPrice(
      cents(props.interval) * seats * (annual() ? 12 : 1)
    );
    if (props.tier === 'premium' && props.state.trialEligible) {
      return t('settingsPlans.trialThen', { total: amount });
    }
    if (props.state.teamRole) {
      return annual()
        ? t('settingsPlans.totalSeatsYear', { total: amount, count: seats })
        : t('settingsPlans.totalSeatsMonth', { total: amount, count: seats });
    }
    return annual()
      ? t('settingsPlans.totalYear', { total: amount })
      : t('settingsPlans.totalMonth', { total: amount });
  };
  return (
    <div class="flex flex-col gap-0.5 text-xs text-ink-muted">
      <p class="text-sm text-ink">{price()}</p>
      <Show when={annual()}>
        <p>
          <span>{t('settingsPlans.billedAnnually')}</span>
          <Show when={!props.state.hasPaid}>
            {', '}
            <span>
              {t('settingsPlans.orMonthly', {
                price: formatPlanPrice(cents('month')),
              })}
            </span>
          </Show>
        </p>
      </Show>
      <Show when={total()}>{(line) => <p>{line()}</p>}</Show>
    </div>
  );
};

/** Plan cards shared by Billing settings and the upgrade paywall. */
export function BillingPlanCard(props: {
  plan: PaidPlanTier;
  /** The interval the card prices at and a purchase starts on. */
  interval: BillingInterval;
  state: CardState;
  /** Choosing this plan ends the subscription's Pro trial. */
  endsTrial?: boolean;
  /** The free-month check failed; Pro stays off until its terms are known. */
  offerUnknown?: boolean;
  onSelectPlan?: (plan: PaidPlanTier, interval: BillingInterval) => void;
}) {
  const reasonId = createUniqueId();
  const name = () => PLAN_BY_TIER[props.plan].name;
  const upgrade = () => isUpgrade(props.state.tier, props.plan);
  const service = () => {
    const kind = PLAN_BY_TIER[props.plan].service;
    if (!kind) return;
    return kind === 'white-glove'
      ? t('settingsPlans.whiteGlove')
      : t('settingsPlans.selfServe');
  };
  const actionLabel = () => {
    if (!props.state.hasPaid) return t('settingsPlans.get', { plan: name() });
    return upgrade()
      ? t('settingsPlans.upgradeTo', { plan: name() })
      : t('settingsPlans.switchTo', { plan: name() });
  };
  /** Why the button is off; undefined while the plan can be chosen. */
  const blockedReason = () => {
    if (props.state.catalog?.[props.plan]?.purchasable === false) {
      return t('settingsPlans.reasonUnavailable');
    }
    if (!props.state.hasPaid && props.state.billingAvailable === false) {
      return t('settingsPlans.reasonNoBilling');
    }
    if (props.state.pending) return t('settingsPlans.reasonPending');
    if (
      !props.state.hasPaid &&
      props.plan === 'premium' &&
      props.state.trialEligible === undefined
    ) {
      return props.offerUnknown
        ? t('settingsPlans.reasonUnknown')
        : t('settingsPlans.reasonChecking');
    }
  };
  return (
    <SettingsCard class="@container/plan-card h-full">
      <section class="flex h-full flex-col gap-4 p-5">
        <header class="flex min-w-0 flex-col gap-1">
          <div class="flex flex-wrap items-center gap-2">
            <h3 class="text-lg font-medium text-ink">{name()}</h3>
            <Show
              when={
                !props.state.hasPaid &&
                props.plan === 'premium' &&
                props.state.trialEligible === true
              }
            >
              <span class="rounded-full bg-accent/10 px-2 py-0.5 text-xs text-accent-ink">
                {t('settingsPlans.trialBadge')}
              </span>
            </Show>
          </div>
          <PlanPrice
            tier={props.plan}
            interval={props.interval}
            state={props.state}
          />
          <Show when={props.state.catalog?.[props.plan]?.description}>
            {(text) => <p class="text-xs text-ink-muted">{text()}</p>}
          </Show>
          <Show when={service()}>
            {(label) => <p class="text-xs text-ink-muted">{label()}</p>}
          </Show>
        </header>
        <Show when={props.onSelectPlan}>
          <div class="flex flex-col gap-1.5">
            <Button
              class="w-full px-3 py-1.5"
              variant="primary"
              disabled={blockedReason() !== undefined}
              aria-describedby={blockedReason() ? reasonId : undefined}
              onClick={() => props.onSelectPlan?.(props.plan, props.interval)}
            >
              {actionLabel()}
            </Button>
            <Show when={blockedReason()}>
              {(reason) => (
                <p id={reasonId} role="status" class="text-xs text-ink-muted">
                  {reason()}
                </p>
              )}
            </Show>
          </div>
        </Show>
        <ul class="flex flex-col gap-3 border-t border-t-edge-muted pt-4 text-sm text-ink-muted">
          <PlanFeatures
            tier={props.plan}
            aiUsageEnabled={props.state.aiUsageEnabled}
            catalog={props.state.catalog}
          />
        </ul>
        <Show
          when={
            !props.state.hasPaid &&
            props.onSelectPlan &&
            props.state.teamRole === 'owner'
          }
        >
          <p class="text-xs text-ink-muted">{t('settingsPlans.wholeTeam')}</p>
        </Show>
        <Show when={props.state.hasPaid && props.onSelectPlan}>
          <div class="flex flex-col gap-1 text-xs text-ink-muted empty:hidden">
            <Show when={upgrade()}>
              <Switch fallback={<p>{t('settingsPlans.prorated')}</p>}>
                <Match
                  when={props.endsTrial && props.state.teamRole === 'owner'}
                >
                  <p>{t('settingsPlans.endsTeamTrial')}</p>
                </Match>
                <Match when={props.endsTrial}>
                  <p>{t('settingsPlans.endsTrial')}</p>
                </Match>
              </Switch>
            </Show>
            <Show when={props.state.teamRole === 'owner'}>
              <p>{t('settingsPlans.ownSeatOnly')}</p>
            </Show>
          </div>
        </Show>
      </section>
    </SettingsCard>
  );
}
