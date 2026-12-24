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
