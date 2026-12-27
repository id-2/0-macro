import {
  formatPlanPrice,
  type PaidPlanTier,
  PLAN_BY_TIER,
} from '@app/features/paywall/plans';
import { t } from '@app/lib/i18n';
import type { BillingInterval } from '@service-auth/generated/schemas/billingInterval';
import { ActionDialogShell, Button, Dialog, RadioGroup } from '@ui';
import { createSignal, For, Show } from 'solid-js';

/**
 * Compact billing-cycle step shown before hosted checkout for plans sold both
 * annually and monthly (Business and Max). Renders as a centered dialog on
 * desktop and a bottom drawer on mobile through `Dialog`.
 */
export function BillingCycleDialog(props: {
  plan: PaidPlanTier | null;
  perSeat?: boolean;
  /** Seats the purchase covers, where it is per seat. */
  seats?: number;
  pending?: boolean;
  monthlyPriceCents?: number;
  annualPricePerMonthCents?: number;
  onClose: () => void;
  onConfirm: (plan: PaidPlanTier, interval: BillingInterval) => void;
}) {
  return (
    <Dialog
      open={props.plan !== null}
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
      position="center"
      class="w-110 max-w-full"
    >
      <Show when={props.plan} keyed>
        {(plan) => (
          <BillingCycleDialogBody
            plan={plan}
            perSeat={props.perSeat}
            seats={props.seats}
            pending={props.pending}
            monthlyPriceCents={props.monthlyPriceCents}
            annualPricePerMonthCents={props.annualPricePerMonthCents}
            onClose={props.onClose}
            onConfirm={props.onConfirm}
          />
        )}
      </Show>
    </Dialog>
  );
}

function BillingCycleDialogBody(props: {
  plan: PaidPlanTier;
  perSeat?: boolean;
  /** Seats the purchase covers, where it is per seat. */
  seats?: number;
  pending?: boolean;
  monthlyPriceCents?: number;
  annualPricePerMonthCents?: number;
  onClose: () => void;
  onConfirm: (plan: PaidPlanTier, interval: BillingInterval) => void;
}) {
  const [interval, setInterval] = createSignal<BillingInterval>('year');

  const planInfo = () => PLAN_BY_TIER[props.plan];
  const monthlyCents = () => props.monthlyPriceCents ?? planInfo().price * 100;
  const annualPerMonthCents = () =>
    props.annualPricePerMonthCents ??
    (planInfo().annualPrice ?? planInfo().price) * 100;
  const annualSavingsCents = () =>
    Math.max(0, (monthlyCents() - annualPerMonthCents()) * 12);
  const perMonth = (cents: number) =>
    props.perSeat
      ? t('settingsPlans.perSeatMonth', { price: formatPlanPrice(cents) })
      : t('settingsPlans.perMonth', { price: formatPlanPrice(cents) });
  /** What checkout charges today, before taxes; unknown until the team loads. */
  const total = () => {
    const seats = props.perSeat ? props.seats : 1;
    if (!seats) return;
    const amount = formatPlanPrice(
      seats *
        (interval() === 'year' ? annualPerMonthCents() * 12 : monthlyCents())
    );
    return props.perSeat
      ? t('settingsPaywall.totalSeats', { total: amount, count: seats })
      : t('settingsPaywall.total', { total: amount });
  };

  const options = () => {
    const annual = annualPerMonthCents();
    const monthly = monthlyCents();
    const savings = annualSavingsCents();
    return [
      {
        value: 'year' as const,
        label: t('settingsPaywall.annually'),
        price: perMonth(annual),
        detail: props.perSeat
          ? t('settingsPaywall.perSeatYear', {
              price: formatPlanPrice(annual * 12),
            })
          : t('settingsPaywall.perYear', {
              price: formatPlanPrice(annual * 12),
            }),
        badge:
          savings > 0
            ? t('settingsPaywall.save', { price: formatPlanPrice(savings) })
            : undefined,
      },
      {
        value: 'month' as const,
        label: t('settingsPaywall.monthly'),
        price: perMonth(monthly),
        detail: t('settingsPaywall.monthlyHint'),
        badge: undefined,
      },
    ];
  };

  return (
    <ActionDialogShell>
      <ActionDialogShell.Body>
        <ActionDialogShell.Header>
          <ActionDialogShell.Title>
            {t('settingsPaywall.cycleTitle', { plan: planInfo().name })}
          </ActionDialogShell.Title>
          <ActionDialogShell.Description>
            {t('settingsPaywall.cycleHint')}
          </ActionDialogShell.Description>
        </ActionDialogShell.Header>

        <RadioGroup
          variant="cards"
          aria-label={t('settingsPaywall.cycleLabel')}
          value={interval()}
          onChange={(value) => {
            if (value === 'year' || value === 'month') {
              setInterval(value);
            }
          }}
        >
          <For each={options()}>
            {(option) => (
              <RadioGroup.Item
                value={option.value}
                class="w-full justify-between px-4 py-3"
              >
                <div class="flex items-start gap-3">
                  <RadioGroup.ItemControl class="mt-0.5" />
                  <div class="flex flex-col gap-0.5">
                    <div class="flex items-center gap-2">
                      <RadioGroup.ItemLabel class="text-sm font-medium text-ink">
                        {option.label}
                      </RadioGroup.ItemLabel>
                      <Show when={option.badge}>
                        {(badge) => (
                          <span class="rounded-full bg-accent/10 px-2 py-0.5 text-xs text-accent-ink">
                            {badge()}
                          </span>
                        )}
                      </Show>
                    </div>
                    <RadioGroup.ItemDescription class="text-xs text-ink-extra-muted">
                      {option.detail}
                    </RadioGroup.ItemDescription>
                  </div>
                </div>
                <span class="shrink-0 text-sm font-medium tabular-nums text-ink">
                  {option.price}
                </span>
              </RadioGroup.Item>
            )}
          </For>
        </RadioGroup>
        <div class="flex flex-col gap-1 text-xs text-ink-muted">
          <Show when={total()}>
            {(line) => (
              <p aria-live="polite" class="text-sm text-ink">
                {line()}
              </p>
            )}
          </Show>
          <p>{t('settingsPaywall.taxes')}</p>
        </div>
      </ActionDialogShell.Body>
      <ActionDialogShell.Footer>
        <Button
          size="sm"
          variant="ghost"
          disabled={props.pending}
          onClick={props.onClose}
        >
          {t('settingsPaywall.cancel')}
        </Button>
        <Button
          size="sm"
          variant="primary"
          disabled={props.pending}
          onClick={() => props.onConfirm(props.plan, interval())}
        >
          {t('settingsPaywall.continue')}
        </Button>
      </ActionDialogShell.Footer>
    </ActionDialogShell>
  );
}
