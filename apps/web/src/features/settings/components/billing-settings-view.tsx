import { BillingCycleDialog } from '@app/features/paywall/components/billing-cycle-dialog';
import {
  defaultInterval,
  type PaidPlanTier,
  PLAN_BY_TIER,
  type PlanTier,
  planPriceCentsAt,
  soldAt,
} from '@app/features/paywall/plans';
import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import CalendarIcon from '@icon/system/regular/calendar-blank.svg';
import EnvelopeIcon from '@icon/system/regular/envelope.svg';
import type { BillingInterval } from '@service-auth/generated/schemas/billingInterval';
import { Button, confirmDialog, Layer } from '@ui';
import { createSignal, For, type JSX, Match, Show, Switch } from 'solid-js';
import {
  type BillingState,
  cardInterval,
  describeSeatPlans,
} from '../core/billing-state';
import { planChangeEndsTrial, planRaiseTrialWarning } from '../plan-raise';
import { SettingsCard, SettingsPage } from '../primitives';
import { BillingPlanCard, PlanFeatures } from './billing-plan-card';

export function BillingSettingsView(props: {
  state: BillingState;
  section?: 'all' | 'plan' | 'breakdown';
  controls?: JSX.Element;
  renewalDate?: string;
  scheduledChange?: { plan: PlanTier; effectiveAt: string };
  subscriptionStatusFailed?: boolean;
  onRefreshStatus?: () => void;
  trialEligibilityFailed?: boolean;
  onRefreshTrialEligibility?: () => void;
  onKeepPlan?: (plan: PaidPlanTier) => void;
  teamSeatDescription?: string;
  onManage: () => void;
  onSelectPlan: (plan: PaidPlanTier, interval: BillingInterval) => void;
  onTeamSettings?: JSX.EventHandler<HTMLAnchorElement, MouseEvent>;
  /** The subscription breakdown, or the computers list when billing is unavailable. */
  computers?: JSX.Element;
}) {
  const showPlan = () =>
    !props.section || props.section === 'all' || props.section === 'plan';
  const showBreakdown = () =>
    !props.section || props.section === 'all' || props.section === 'breakdown';
  // Free-tier checkouts for plans with annual and monthly options confirm
  // the billing cycle in a compact dialog before launching Stripe Checkout.
  const [cyclePlan, setCyclePlan] = createSignal<PaidPlanTier | null>(null);
  const cyclePrice = (interval: BillingInterval) => {
    const plan = cyclePlan();
    return plan
      ? planPriceCentsAt(plan, interval, props.state.catalog)
      : undefined;
  };
  // On a Pro trial, the first seat above Pro ends the trial and charges the
  // full price today, so that move asks first.
  const confirmEndingTrial = async (
    plan: PaidPlanTier,
    interval: BillingInterval
  ) => {
    const confirmed = await confirmDialog(
      planRaiseTrialWarning(props.state, plan, interval)
    );
    if (confirmed) props.onSelectPlan(plan, interval);
  };
  const handleSelectPlan = (plan: PaidPlanTier, interval: BillingInterval) => {
    if (!props.state.hasPaid && PLAN_BY_TIER[plan].annualPrice !== undefined) {
      setCyclePlan(plan);
      return;
    }
    if (planChangeEndsTrial(props.state, plan)) {
      fireAndForget(confirmEndingTrial(plan, interval), 'billing-settings');
      return;
    }
    props.onSelectPlan(plan, interval);
  };
  // A paid plan change keeps the subscription's interval, so until it is
  // known no card is priced or offered.
  const offeredPlans = () =>
    (['premium', 'business', 'max'] as const).filter((plan) => {
      if (!props.state.hasPaid) return true;
      const interval = props.state.interval;
      if (interval === undefined || plan === props.state.tier) return false;
      return soldAt(plan, interval);
    });
  const formatDate = (value: string | undefined) => {
    if (!value) return;
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return;
    return date.toLocaleDateString(formatLocale(), {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
    });
  };
  const scheduledChange = () => {
    const change = props.scheduledChange;
    const date = formatDate(change?.effectiveAt);
    return change && date ? { ...change, date } : undefined;
  };
  /** Whose plan this is, so a team seat is never mistaken for a personal one. */
  const scope = () => {
    if (props.state.teamRole === 'owner') return t('settingsPlans.scopeTeam');
    if (props.state.teamRole === 'member' && props.state.billedThroughTeam) {
      return t('settingsPlans.scopeSeat');
    }
    return t('settingsPlans.scopePersonal');
  };
  const showPlans = () =>
    props.state.canChangePlan &&
    props.state.tier !== 'max' &&
    offeredPlans().length > 0 &&
    (props.state.hasPaid || !props.state.existingSubscription);
  /** Why no plan is offered, where nothing else on the page says so. */
  const noPlansReason = () => {
    if (showPlans()) return;
    const state = props.state;
    if (state.teamRole === 'member') {
      return state.billedThroughTeam || state.tier === 'free'
        ? undefined
        : t('settingsPlans.ownerOnly');
    }
    if (state.tier === 'max') return t('settingsPlans.highest');
    if (state.teamReady === false) return t('settingsPlans.teamLoading');
    if (!state.canManageSubscription) return t('settingsPlans.noPermission');
    if (
      state.hasPaid &&
      state.interval === undefined &&
      !props.subscriptionStatusFailed
    ) {
      return t('settingsPlans.intervalLoading');
    }
  };
  return (
    <SettingsPage
      title={t('settingsPlans.title')}
      description={
        <span class="inline-flex flex-wrap items-center gap-x-1.5">
          <span>{t('settingsPlans.contactPrompt')}</span>
          <a
            class="text-link hover:text-link-hover visited:text-link-visited inline-flex items-center gap-1"
            href="mailto:support@rox.one"
          >
            {t('settingsPlans.contactAction')}
            <EnvelopeIcon aria-hidden="true" class="size-4" />
          </a>
        </span>
      }
    >
      {props.controls}
      <Show when={showPlan()}>
        <section
          data-settings-target="subscription"
          tabIndex={-1}
          class="flex scroll-mt-4 flex-col gap-4 outline-none"
        >
          <h2 class="text-base font-medium text-ink">
            {t('settingsPlans.subscription')}
          </h2>
          <SettingsCard>
            <section class="flex flex-col gap-4 p-5">
              <header class="flex items-center gap-2">
                <div class="flex flex-col gap-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <h3 class="text-lg font-medium text-ink">
                      {t('settingsPlans.planName', {
                        plan: PLAN_BY_TIER[props.state.tier].name,
                      })}
                    </h3>

                    <Layer depth={3}>
                      <span class="text-xs text-ink-muted px-1.5 py-0.25 border border-edge-muted rounded-md bg-active">
                        {t('settingsPlans.current')}
                      </span>
                    </Layer>
                    <span class="text-xs text-ink-muted">{scope()}</span>
                  </div>
                  <Switch>
                    <Match
                      when={
                        props.state.teamRole === 'member' &&
                        props.state.billedThroughTeam
                      }
                    >
                      <p class="text-ink-muted text-xs">
                        {t('settingsPlans.seatByTeam')}{' '}
                        <a
                          class="text-link hover:text-link-hover"
                          href="/app/settings/team-members"
                          onClick={props.onTeamSettings}
                        >
                          {t('settingsPlans.openTeam')}
                        </a>
                      </p>
                    </Match>
                    <Match
                      when={
                        props.state.teamRole === 'member' &&
                        props.state.tier === 'free'
                      }
                    >
                      <p class="text-ink-muted text-xs">
                        {t('settingsPlans.freeTeam')}
                      </p>
                    </Match>
                    <Match
                      when={
                        props.state.hasPaid &&
                        props.state.teamRole === 'owner' &&
                        (props.teamSeatDescription || props.state.teamPlans)
                      }
                    >
                      <p class="text-ink-muted text-xs">
                        {props.teamSeatDescription ||
                          t('settingsPlans.paidSeats', {
                            count: props.state.teamPlans?.length ?? 0,
                            seats: describeSeatPlans(
                              props.state.teamPlans ?? []
                            ),
                          })}{' '}
                        <a
                          class="text-link hover:text-link-hover"
                          href="/app/settings/team-members"
                          onClick={props.onTeamSettings}
                        >
                          {t('settingsPlans.openTeamSettings')}
                        </a>
                      </p>
                    </Match>
                  </Switch>
                  <Show
                    when={props.state.hasPaid && formatDate(props.renewalDate)}
                  >
                    {(date) => (
                      <p class="text-xs text-ink-muted">
                        {scheduledChange()?.plan === 'free'
                          ? t('settingsPlans.endsOn', { date: date() })
                          : t('settingsPlans.periodEndsOn', { date: date() })}
                      </p>
                    )}
                  </Show>
                </div>

                <Show
                  when={
                    props.state.canManageBilling &&
                    (props.state.hasPaid || props.state.existingSubscription)
                  }
                >
                  <Button
                    class="ml-auto bg-active"
                    size="sm"
                    variant="secondary"
                    title={t('settingsPlans.manageLabel')}
                    onClick={props.onManage}
                  >
                    {t('settingsPlans.manage')}
                  </Button>
                </Show>
              </header>
              <Show
                when={
                  props.state.canManageBilling &&
                  props.state.existingSubscription &&
                  !props.state.hasPaid
                }
              >
                <p role="status" class="text-sm text-ink-muted">
                  {t('settingsPlans.existing')}
                </p>
              </Show>
              <ul class="border-t border-t-edge-muted pt-4 flex flex-wrap gap-4 text-sm text-ink-muted">
                <PlanFeatures
                  tier={props.state.tier}
                  aiUsageEnabled={props.state.aiUsageEnabled}
                  catalog={props.state.catalog}
                />
              </ul>
            </section>
          </SettingsCard>
          <Show when={props.subscriptionStatusFailed}>
            <div
              class="flex flex-wrap items-center gap-3 px-4 text-xs text-ink-muted"
              role="status"
            >
              <p>{t('settingsPlans.statusFailed')}</p>
              <Button variant="ghost" size="sm" onClick={props.onRefreshStatus}>
                {t('settingsPlans.retry')}
              </Button>
            </div>
          </Show>
          <Show when={scheduledChange()}>
            {(change) => (
              <SettingsCard>
                <div
                  class="flex flex-wrap items-center gap-3 p-4"
                  role="status"
                >
                  <CalendarIcon class="size-4 shrink-0 text-ink-muted" />
                  <p class="min-w-0 flex-1 text-sm text-ink">
                    {change().plan === 'free'
                      ? t('settingsPlans.cancelScheduled', {
                          date: change().date,
                        })
                      : t('settingsPlans.downgradeScheduled', {
                          plan: PLAN_BY_TIER[change().plan].name,
                          date: change().date,
                        })}
                  </p>
                  <Show
                    when={
                      props.state.canChangePlan && props.state.tier !== 'free'
                    }
                  >
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={props.state.pending}
                      onClick={() => {
                        const tier = props.state.tier;
                        if (tier !== 'free') props.onKeepPlan?.(tier);
                      }}
                    >
                      {t('settingsPlans.keep', {
                        plan: PLAN_BY_TIER[props.state.tier].name,
                      })}
                    </Button>
                  </Show>
                </div>
              </SettingsCard>
            )}
          </Show>
        </section>
      </Show>

      <Show when={showBreakdown()}>
        <Show
          when={props.computers}
          fallback={
            <Show when={props.section === 'breakdown'}>
              <SettingsCard>
                <div class="px-5 py-4 text-sm text-ink-muted">
                  {t('settingsNav.billingBreakdownEmpty')}
                </div>
              </SettingsCard>
            </Show>
          }
        >
          {props.computers}
        </Show>
      </Show>

      <Show
        when={showPlan() && showPlans()}
        fallback={
          <Show when={showPlan() && noPlansReason()}>
            {(reason) => (
              <p role="status" class="px-1 text-sm text-ink-muted">
                {reason()}
              </p>
            )}
          </Show>
        }
      >
        <section
          data-settings-target="upgrade"
          tabIndex={-1}
          class="@container/plan-options flex scroll-mt-4 flex-col gap-4 outline-none"
        >
          <div class="flex flex-col gap-1">
            <h2 class="text-base font-medium text-ink">
              {props.state.hasPaid && props.state.aiUsageEnabled
                ? t('settingsPlans.moreAi')
                : t('settingsPlans.upgradeTitle')}
            </h2>
            <p class="text-xs text-ink-muted">
              {t('settingsPlans.pricesNote')}
            </p>
          </div>
          <Show
            when={
              !props.state.hasPaid && props.state.billingAvailable === false
            }
          >
            <p role="status" class="text-sm text-ink-muted">
              {t('settingsPlans.noBilling')}
            </p>
          </Show>
          <Show when={props.trialEligibilityFailed}>
            <div
              role="alert"
              class="flex flex-wrap items-center gap-3 text-sm text-ink-muted"
            >
              <p class="min-w-0 flex-1">{t('settingsPlans.offerFailed')}</p>
              <Button
                variant="ghost"
                size="sm"
                onClick={props.onRefreshTrialEligibility}
              >
                {t('settingsPlans.retry')}
              </Button>
            </div>
          </Show>
          <div
            class="grid grid-cols-1 gap-6"
            classList={{
              '@2xl/plan-options:grid-cols-2': offeredPlans().length === 2,
              '@4xl/plan-options:grid-cols-3': offeredPlans().length === 3,
            }}
          >
            <For each={offeredPlans()}>
              {(plan) => (
                <BillingPlanCard
                  plan={plan}
                  interval={cardInterval(
                    plan,
                    props.state,
                    defaultInterval(plan)
                  )}
                  state={props.state}
                  endsTrial={planChangeEndsTrial(props.state, plan)}
                  offerUnknown={props.trialEligibilityFailed}
                  onSelectPlan={handleSelectPlan}
                />
              )}
            </For>
          </div>
        </section>
      </Show>
      <Show when={showPlan()}>
        <BillingCycleDialog
          plan={cyclePlan()}
          perSeat={!!props.state.teamRole}
          pending={props.state.pending}
          seats={props.state.teamPlans?.length}
          monthlyPriceCents={cyclePrice('month')}
          annualPricePerMonthCents={cyclePrice('year')}
          onClose={() => setCyclePlan(null)}
          onConfirm={(plan, chosen) => {
            setCyclePlan(null);
            props.onSelectPlan(plan, chosen);
          }}
        />
      </Show>
    </SettingsPage>
  );
}
