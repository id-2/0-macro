<<<<<<< HEAD
import {
  type CatalogPlan,
  canPurchase,
  catalogRow,
  PLAN_UNAVAILABLE,
  type PlanCatalog,
  type PlanId,
  PRICE_UNCONFIRMED,
  PRO_TRIAL_DAYS,
  planPriceLabel,
  planValueLabel,
} from '../../marketing/core/plan-catalog';

/** Rows of the shared plan catalog the signup comparison shows. */
const SIGNUP_ROWS = [
  'emailAccounts',
  'emailFooter',
  'models',
  'routines',
  'storage',
  'calls',
||||||| 969dd62ca1
/** Preview copy aligned with the app's plan definitions and paywall messages.
 * Email limits: authentication_service/api/link/gmail.rs; branding:
 * email-compose/core/constants.ts; active routines:
 * scheduled_action/src/domain/routine_limit.rs; other gates: PaywallState and
 * PaywallComponent.
 * Keep this local to the standalone website, which cannot import app modules. */
export const PLAN_COMPARISON = [
  { feature: 'Connected email accounts', guest: 'Up to 2', pro: 'Unlimited' },
  {
    feature: 'Email branding',
    guest: '“Sent with Macro” footer',
    pro: 'No watermark',
  },
  { feature: 'AI models', guest: 'Gemini 4 Hydrogen', pro: 'All models' },
  { feature: 'Active routines', guest: '10', pro: '1,000' },
  { feature: 'Storage', guest: '5 GB', pro: '100 GB' },
  {
    feature: 'Calls, recording & transcription',
    guest: 'Not included',
    pro: 'Included',
  },
=======
/** Preview copy aligned with the app's plan definitions and paywall messages.
 * Email limits: authentication_service/api/link/gmail.rs; active routines:
 * scheduled_action/src/domain/routine_limit.rs; other gates: PaywallState and
 * PaywallComponent.
 * Keep this local to the standalone website, which cannot import app modules. */
export const PLAN_COMPARISON = [
  { feature: 'Connected email accounts', guest: 'Up to 2', pro: 'Unlimited' },
  { feature: 'AI models', guest: 'Gemini 4 Hydrogen', pro: 'All models' },
  { feature: 'Active routines', guest: '10', pro: '1,000' },
  { feature: 'Storage', guest: '5 GB', pro: '100 GB' },
  {
    feature: 'Calls, recording & transcription',
    guest: 'Not included',
    pro: 'Included',
  },
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
] as const;

export function signupComparison(catalog: PlanCatalog<PlanId>) {
  return SIGNUP_ROWS.map((id) => {
    const row = catalogRow(catalog, id);
    return {
      id,
      feature: row.label,
      free: planValueLabel(row.values.free),
      pro: planValueLabel(row.values.pro),
    };
  });
}

/** The price line under a plan's name at signup. */
export function signupTerms(plan: CatalogPlan): string {
  if (plan.availability === 'unavailable') return PLAN_UNAVAILABLE;
  if (plan.price.status === 'free') return 'Free';
  if (!canPurchase(plan)) return PRICE_UNCONFIRMED;
  return `${PRO_TRIAL_DAYS} days free, then ${planPriceLabel(plan).amount}/user/month`;
}
