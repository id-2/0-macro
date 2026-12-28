import type { JSX } from 'solid-js';
import {
  canPurchase,
  catalogPlan,
  catalogRow,
  PLAN_CATALOG,
  PLAN_PRICES,
  PRO_TRIAL_DAYS,
} from '../../marketing/core/plan-catalog';
import { ContinueButton } from '../flow/shared';

/** Presentation only: the host supplies payment UI and handles completion. */
export function PlanSelection(props: {
  onContinue: () => void;
  payment: JSX.Element;
  disabled?: boolean;
}) {
  return (
    <section class="mx-auto flex w-full max-w-lg flex-col py-2 sm:py-4">
      <header class="text-center">
        <h1
          tabindex="-1"
          class="font-[family-name:var(--site-heading-font)] text-[clamp(1.75rem,8vw,3rem)] font-normal leading-[1.12] tracking-tight text-balance outline-none"
        >
          Free Claude &amp; GPT for {PRO_TRIAL_DAYS} days.
        </h1>
        <p class="mx-auto mt-6 max-w-[400px] text-sm leading-6 text-ink-muted text-balance sm:text-[15px]">
          Every AI model and {catalogRow(PLAN_CATALOG, 'storage').values.pro} of
          storage. Your first {PRO_TRIAL_DAYS} days on us then{' '}
          {PLAN_PRICES.pro.monthly}/user/month.
        </p>
      </header>

      <div class="glass-input mt-9 overflow-hidden rounded-2xl bg-ink/[0.065]">
        <div
          role="region"
          aria-label="Payment details"
          tabindex="0"
          class="max-h-[min(360px,50svh)] overflow-y-auto overscroll-contain p-5 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ink"
        >
          {props.payment}
        </div>
      </div>

      <ContinueButton
        label={`Start ${PRO_TRIAL_DAYS} day trial`}
        disabled={
          props.disabled || !canPurchase(catalogPlan(PLAN_CATALOG, 'pro'))
        }
        onClick={props.onContinue}
      />
      <p class="mx-auto mt-3 max-w-52 text-center text-xs leading-5 text-ink-extra-muted">
        <span class="block">
          {PLAN_PRICES.pro.monthly}/user/month, billed monthly
        </span>
        <span class="block">after the trial. Cancel anytime.</span>
      </p>
    </section>
  );
}
