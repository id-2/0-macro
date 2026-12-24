/**
 * The one source for Rox's own plans: the pricing cards, the comparison
 * matrix, the signup comparison, the savings calculators and the prices quoted
 * in copy all read it. Competitor prices live in `savings-calculator.ts` and
 * `pricing-comparison.ts`.
 *
 * The website cannot import app modules, so check a change against the app's
 * own definitions: prices and limits in `apps/web/src/features/paywall/plans.ts`
 * and `apps/web/src/features/onboarding/core/plan-comparison.ts`, active
 * routines in `crates/ai/routines/scheduled_action/core/src/routine_limit.rs`,
 * the email footer in `apps/web/src/features/email-compose/core/constants.ts`.
 *
 * The website cannot import app modules, so check a change against the app's
 * own definitions: prices in `apps/web/src/features/paywall/plans.ts`, limits
 * in `apps/web/src/features/onboarding/core/plan-comparison.ts`, active
 * routines in `crates/ai/routines/scheduled_action/core/src/routine_limit.rs`,
 * the email footer in `apps/web/src/features/email-compose/core/constants.ts`.
 */
import { formatUsd } from './format-usd';

export type PlanId = 'free' | 'pro' | 'business' | 'max';

export type PlanPrice =
  | { status: 'free' }
  | {
      status: 'confirmed';
      /** Per seat, billed monthly. */
      monthlyCents: number;
      /** Per seat per month when billed annually, for plans sold annually. */
      annualMonthlyCents?: number;
    }
  /** Not decided or not verified yet. Never shown as an amount, or as free. */
  | { status: 'unconfirmed' };

export type CatalogPlan<Id extends string = string> = {
  id: Id;
  name: string;
  price: PlanPrice;
  availability: 'available' | 'unavailable';
  note: string;
  service: 'Self-serve' | 'White-glove' | null;
  cta: string;
  event: string;
  features: readonly string[];
};

/** `true` is included, `false` is not, a string is shown as written. */
export type PlanValue = boolean | string;

export type CatalogRow<Id extends string = string> = {
  id: string;
  label: string;
  /** A plan with no value is shown as not confirmed, never as included. */
  values: Readonly<Partial<Record<Id, PlanValue>>>;
};

export type PlanCatalog<Id extends string = string> = {
  plans: readonly CatalogPlan<Id>[];
  groups: readonly { name: string; rows: readonly CatalogRow<Id>[] }[];
};

export const PRICE_UNCONFIRMED = 'Price not confirmed';
export const PLAN_UNAVAILABLE = 'Not available';

/** The amount and terms every view shows for a plan. */
export function planPriceLabel(plan: CatalogPlan): {
  amount: string;
  terms: string;
} {
  const { price } = plan;
  switch (price.status) {
    case 'free':
      return { amount: formatUsd(0), terms: 'per seat / month' };
    case 'unconfirmed':
      return { amount: PRICE_UNCONFIRMED, terms: '' };
    case 'confirmed':
      return price.annualMonthlyCents === undefined
        ? {
            amount: formatUsd(price.monthlyCents),
            terms: 'per seat / month, billed monthly',
          }
        : {
            amount: formatUsd(price.annualMonthlyCents),
            terms: `per seat / month, billed annually · ${formatUsd(price.monthlyCents)} monthly`,
          };
  }
}

/** Only an available plan with a known price has a signup or purchase action. */
export function canPurchase(plan: CatalogPlan): boolean {
  return (
    plan.availability === 'available' && plan.price.status !== 'unconfirmed'
  );
}

export function planValueLabel(value: PlanValue | undefined): string {
  if (value === undefined) return 'Not confirmed';
  if (typeof value === 'string') return value;
  return value ? 'Included' : 'Not included';
}

export function catalogPlan<Id extends string>(
  catalog: PlanCatalog<Id>,
  id: Id
): CatalogPlan<Id> {
  const plan = catalog.plans.find((item) => item.id === id);
  if (!plan) throw new Error(`Unknown plan: ${id}`);
  return plan;
}

export function catalogRow<Id extends string>(
  catalog: PlanCatalog<Id>,
  id: string
): CatalogRow<Id> {
  const row = catalog.groups
    .flatMap((group) => group.rows)
    .find((item) => item.id === id);
  if (!row) throw new Error(`Unknown plan row: ${id}`);
  return row;
}

/** Limits used by both a plan's card and its matrix column. */
const LIMITS = {
  free: {
    models: 'Gemini 4 Hydrogen',
    usage: 'Limited',
    emailAccounts: 'Up to 2',
    storage: '5 GB',
    routines: '10',
  },
  pro: {
    models: 'All',
    usage: 'Standard',
    emailAccounts: 'Unlimited',
    storage: '100 GB',
    routines: '1,000',
  },
  business: {
    models: 'All',
    usage: '3× Pro',
    emailAccounts: 'Unlimited',
    storage: '500 GB',
    routines: '3,000',
  },
  max: {
    models: 'All',
    usage: '10× Pro',
    emailAccounts: 'Unlimited',
    storage: '1 TB',
    routines: '10,000',
  },
} as const;

type Limit = keyof (typeof LIMITS)[PlanId];

const limitRow = (id: Limit, label: string): CatalogRow<PlanId> => ({
  id,
  label,
  values: {
    free: LIMITS.free[id],
    pro: LIMITS.pro[id],
    business: LIMITS.business[id],
    max: LIMITS.max[id],
  },
});

const row = (
  id: string,
  label: string,
  free: PlanValue,
  pro: PlanValue,
  business: PlanValue,
  max: PlanValue
): CatalogRow<PlanId> => ({
  id,
  label,
  values: { free, pro, business, max },
});

export const PRO_TRIAL_DAYS = 30;

export const PLAN_CATALOG: PlanCatalog<PlanId> = {
  plans: [
    {
      id: 'free',
      name: 'Free',
      price: { status: 'free' },
      availability: 'available',
      note: 'Start here.',
      service: null,
      cta: 'Start for free',
      event: 'pricing_free_connect_google',
      features: [
        `${LIMITS.free.models} · ${LIMITS.free.usage} AI usage`,
        `${LIMITS.free.emailAccounts} email accounts · ${LIMITS.free.storage} storage`,
      ],
    },
    {
      id: 'pro',
      name: 'Pro',
      price: { status: 'confirmed', monthlyCents: 4000 },
      availability: 'available',
      note: `${PRO_TRIAL_DAYS} days free`,
      service: 'Self-serve',
      cta: 'Try Pro',
      event: 'pricing_paid_connect_google',
      features: [
        `${LIMITS.pro.models} AI models · ${LIMITS.pro.usage} usage`,
        `${LIMITS.pro.emailAccounts} email accounts · ${LIMITS.pro.storage} storage`,
        'Calls, recording, and transcription',
      ],
    },
    {
      id: 'business',
      name: 'Business',
      price: {
        status: 'confirmed',
        monthlyCents: 9000,
        annualMonthlyCents: 8000,
      },
      availability: 'available',
      note: `${LIMITS.business.usage} usage`,
      service: 'White-glove',
      cta: 'Get Business',
      event: 'pricing_business_connect_google',
      features: [
        `${LIMITS.business.models} AI models · ${LIMITS.business.usage} usage · ${LIMITS.business.routines} active routines`,
        'SSO/SAML, signed DPA, security and IT reviews',
        'Annual contracts, invoicing, and priority support',
      ],
    },
    {
      id: 'max',
      name: 'Max',
      price: {
        status: 'confirmed',
        monthlyCents: 22000,
        annualMonthlyCents: 20000,
      },
      availability: 'available',
      note: `${LIMITS.max.usage} usage`,
      service: 'White-glove',
      cta: 'Get Max',
      event: 'pricing_max_connect_google',
      features: [
        `${LIMITS.max.models} AI models · ${LIMITS.max.usage} usage`,
        `${LIMITS.max.emailAccounts} email accounts · ${LIMITS.max.storage} storage`,
        'Everything in Business',
      ],
    },
  ],
  groups: [
    {
      name: 'AI and agents',
      rows: [
        limitRow('usage', 'AI usage'),
        limitRow('models', 'AI models'),
        row('agents', 'Agents with workspace context', true, true, true, true),
        limitRow('routines', 'Active routines'),
      ],
    },
    {
      name: 'Workspace',
      rows: [
        limitRow('emailAccounts', 'Connected email accounts'),
        limitRow('storage', 'Storage'),
        row(
          'calls',
          'Calls, recording, and transcription',
          false,
          true,
          true,
          true
        ),
      ],
    },
    {
      name: 'Branding and teams',
      rows: [
        row(
          'emailFooter',
          '"Sent with Rox" email footer',
          'Added',
          'Removed',
          'Removed',
          'Removed'
        ),
        row(
          'teamMemory',
          'Team-level memory for your agents',
          true,
          true,
          true,
          true
        ),
        row('subteams', 'Subteams', false, false, 'Coming soon', 'Coming soon'),
      ],
    },
    {
      name: 'Security and billing',
      rows: [
        row('sso', 'SSO/SAML', false, false, true, true),
        row('dpa', 'Signed DPA', false, false, true, true),
        row(
          'securityReviews',
          'Security and IT reviews',
          false,
          false,
          true,
          true
        ),
        row(
          'billing',
          'Billing',
          '—',
          'Monthly',
          'Annual or monthly',
          'Annual or monthly'
        ),
        row(
          'contract',
          'Annual contract, invoice, PO, net-30',
          false,
          false,
          true,
          true
        ),
        row(
          'onboarding',
          'Onboarding',
          'Self-serve',
          'Self-serve',
          'White-glove',
          'White-glove'
        ),
        row('support', 'Priority support', false, false, true, true),
      ],
    },
  ],
};

function publishedPrice(id: PlanId) {
  const { price } = catalogPlan(PLAN_CATALOG, id);
  if (price.status !== 'confirmed')
    throw new Error(`Plan ${id} has no confirmed price to quote`);
  return {
    monthly: formatUsd(price.monthlyCents),
    annual: formatUsd(price.annualMonthlyCents ?? price.monthlyCents),
    monthlyCents: price.monthlyCents,
  };
}

/** Prices quoted in copy and used by the calculators. */
export const PLAN_PRICES = {
  pro: publishedPrice('pro'),
  business: publishedPrice('business'),
  max: publishedPrice('max'),
};
