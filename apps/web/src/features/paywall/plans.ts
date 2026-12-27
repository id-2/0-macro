import { formatLocale, t } from '@app/lib/i18n';
import type { BillingInterval } from '@service-auth/generated/schemas/billingInterval';

/** API tier identifiers remain stable; `premium` is displayed as Pro. */
export type PlanTier = 'free' | 'premium' | 'business' | 'max';
/** Pro is bought and run by the customer; Business and Max get onboarding and
 * a contact from the Macro team. */
export type PlanService = 'self-serve' | 'white-glove';
export type Plan = {
  tier: PlanTier;
  name: string;
  /** Month-to-month price per seat, dollars. */
  price: number;
  /** Price per seat per month when billed annually; absent for plans not
   * sold annually. */
  annualPrice?: number;
  service?: PlanService;
  highlighted: boolean;
};

/** The interval a plan's checkout starts on: annual where it is sold. */
export function defaultInterval(tier: PaidPlanTier): BillingInterval {
  return PLAN_BY_TIER[tier].annualPrice === undefined ? 'month' : 'year';
}

/** Whether `tier` can be bought at `interval`. Pro is monthly only. */
export function soldAt(tier: PaidPlanTier, interval: BillingInterval): boolean {
  return interval === 'month' || PLAN_BY_TIER[tier].annualPrice !== undefined;
}

/** A plan's price per seat per month at `interval`, dollars. */
export function planPriceAt(tier: PlanTier, interval: BillingInterval): number {
  const plan = PLAN_BY_TIER[tier];
  if (interval === 'year' && plan.annualPrice !== undefined) {
    return plan.annualPrice;
  }
  return plan.price;
}

/** Plans cheapest first, so a move to a later one is an upgrade. */
const PLAN_ORDER: readonly PlanTier[] = ['free', 'premium', 'business', 'max'];

/** Whether moving from `from` to `to` is an upgrade (charged now) rather
 * than a downgrade (at renewal). */
export function isUpgrade(from: PlanTier, to: PlanTier): boolean {
  return PLAN_ORDER.indexOf(to) > PLAN_ORDER.indexOf(from);
}

/**
 * Included AI per seat per period in cents at provider cost, by tier. The
 * backend owns these numbers; read them from the plan catalog with
 * `useIncludedAiCentsByTier` (`@queries/auth`) rather than hard-coding them.
 * Empty until the catalog has loaded.
 */
export type IncludedAiCentsByTier = Partial<Record<PlanTier, number>>;

/** "$20" for whole dollars, "$12.50" otherwise; undefined while unknown. */
export function formatPlanPrice(cents: number): string;
export function formatPlanPrice(cents: number | undefined): string | undefined;
export function formatPlanPrice(cents: number | undefined): string | undefined {
  if (cents === undefined) return undefined;
  const dollars = cents / 100;
  return Number.isInteger(dollars)
    ? `$${dollars.toLocaleString(formatLocale())}`
    : `$${dollars.toLocaleString(formatLocale(), {
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
      })}`;
}
/** Tiers that correspond to real Stripe products. Excludes 'free'. */
export type PaidPlanTier = Exclude<PlanTier, 'free'>;

const UPGRADE_PLANS: Record<PlanTier, readonly PaidPlanTier[]> = {
  free: ['premium', 'business', 'max'],
  premium: ['business', 'max'],
  business: ['max'],
  max: [],
};

/** The paywall offers only tiers above the current plan. */
export function getUpgradePlans(tier: PlanTier): readonly PaidPlanTier[] {
  return UPGRADE_PLANS[tier];
}

const FREE_PLAN = {
  tier: 'free',
  name: 'Free',
  price: 0,
  highlighted: false,
} as const satisfies Plan;

const PREMIUM_PLAN = {
  tier: 'premium',
  name: 'Pro',
  price: 40,
  service: 'self-serve',
  highlighted: true,
} as const satisfies Plan;

const BUSINESS_PLAN = {
  tier: 'business',
  name: 'Business',
  price: 90,
  annualPrice: 80,
  service: 'white-glove',
  highlighted: false,
} as const satisfies Plan;

const MAX_PLAN = {
  tier: 'max',
  name: 'Max',
  price: 220,
  annualPrice: 200,
  service: 'white-glove',
  highlighted: false,
} as const satisfies Plan;

export const PLANS = [
  FREE_PLAN,
  PREMIUM_PLAN,
  BUSINESS_PLAN,
  MAX_PLAN,
] as const satisfies Plan[];

export const PLAN_BY_TIER: Record<PlanTier, Plan> = {
  free: FREE_PLAN,
  premium: PREMIUM_PLAN,
  business: BUSINESS_PLAN,
  max: MAX_PLAN,
};

/** Older checkout services still use the API tier's old display name. */
export function billingMessage(message: string): string {
  return message.replace(/\bPremium\b/g, PLAN_BY_TIER.premium.name);
}

interface PlanFeature {
  label: string;
  values: Record<PlanTier, string>;
  /** Shown only where AI usage billing applies. */
  aiUsageBilling?: boolean;
}

/** Product copy for included usage, relative to Pro rather than dollar allowances. */
export const PLAN_USAGE_LABELS: Record<PlanTier, string> = {
  free: 'Limited usage',
  premium: 'Standard usage',
  business: '3× usage',
  max: '10× usage',
};

/** Routines each plan keeps active at once; mirrors `RoutineLimit::for_plan` in `crates/ai/routines/scheduled_action`. */
const ACTIVE_ROUTINES: Record<PlanTier, number> = {
  free: 10,
  premium: 1000,
  business: 3000,
  max: 10_000,
};

/** The same limits as the English comparison tables write them. */
export const PLAN_ACTIVE_ROUTINES: Record<PlanTier, string> = {
  free: '10',
  premium: '1,000',
  business: '3,000',
  max: '10,000',
};

/** What the server's plan catalog says about one plan. */
export type PlanTerms = {
  monthlyCents: number;
  /** Absent for plans not sold annually. */
  annualPerMonthCents?: number;
  includedAiCents: number;
  /** Whether a new purchase or plan move may pick this plan today. */
  purchasable: boolean;
};

/**
 * Terms by tier from the server's catalog, which owns prices and AI
 * allowances. Empty until it loads; the constants above stand in until then.
 */
export type PlanCatalog = Partial<Record<PlanTier, PlanTerms>>;

export function toPlanCatalog(
  entries: readonly {
    tier: PlanTier;
    monthly_price_cents: number;
    annual_price_per_month_cents?: number | null;
    included_ai_cents_per_seat: number;
    purchasable: boolean;
  }[]
): PlanCatalog {
  return Object.fromEntries(
    entries.map((entry) => [
      entry.tier,
      {
        monthlyCents: entry.monthly_price_cents,
        annualPerMonthCents: entry.annual_price_per_month_cents ?? undefined,
        includedAiCents: entry.included_ai_cents_per_seat,
        purchasable: entry.purchasable,
      },
    ])
  );
}

/** A plan's price per seat per month at `interval`, cents, from the catalog
 * when it has loaded. */
export function planPriceCentsAt(
  tier: PlanTier,
  interval: BillingInterval,
  catalog?: PlanCatalog
): number {
  const terms = catalog?.[tier];
  if (!terms) return planPriceAt(tier, interval) * 100;
  return interval === 'year'
    ? (terms.annualPerMonthCents ?? terms.monthlyCents)
    : terms.monthlyCents;
}

/** A plan's AI allowance as a multiple of Pro's. */
function usageTimesPro(
  tier: 'business' | 'max',
  catalog: PlanCatalog | undefined
): number {
  const own = catalog?.[tier]?.includedAiCents;
  const pro = catalog?.premium?.includedAiCents;
  if (own && pro) return Math.round((own / pro) * 10) / 10;
  return tier === 'max' ? 10 : 3;
}

/** The plan's AI allowance in words, with its unit and period. */
function planUsage(tier: PlanTier, catalog: PlanCatalog | undefined): string {
  if (tier === 'free') return t('settingsPlans.usageFree');
  if (tier === 'premium') return t('settingsPlans.usagePro');
  return t('settingsPlans.usageTimes', {
    count: usageTimesPro(tier, catalog),
  });
}

/** Billing and paywall bullets; the Free and Pro usage lines need the flag. */
export function planBenefits(
  tier: PlanTier,
  aiUsageBilling: boolean,
  catalog?: PlanCatalog
): string[] {
  const usage = planUsage(tier, catalog);
  const routines = t('settingsPlans.routines', {
    count: ACTIVE_ROUTINES[tier],
  });
  switch (tier) {
    case 'free':
      return [
        t('settingsPlans.modelR1'),
        ...(aiUsageBilling ? [usage] : []),
        t('settingsPlans.mcp'),
        routines,
        t('settingsPlans.inboxes', { count: 2 }),
        t('settingsPlans.storageGb', { count: 5 }),
      ];
    case 'premium':
      return [
        t('settingsPlans.allAgents'),
        t('settingsPlans.allModels'),
        ...(aiUsageBilling ? [usage] : []),
        t('settingsPlans.noWatermark'),
        routines,
        t('settingsPlans.inboxesUnlimited'),
        t('settingsPlans.storageGb', { count: 100 }),
      ];
    case 'business':
      return [
        t('settingsPlans.everythingIn', { plan: PREMIUM_PLAN.name }),
        usage,
        routines,
        t('settingsPlans.security'),
        t('settingsPlans.invoicing'),
        t('settingsPlans.support'),
      ];
    case 'max':
      return [
        t('settingsPlans.everythingIn', { plan: BUSINESS_PLAN.name }),
        usage,
        routines,
        t('settingsPlans.storageTb', { count: 1 }),
      ];
  }
}

const PLAN_FEATURE_ROWS: PlanFeature[] = [
  {
    label: 'AI Agent',
    values: {
      free: 'Rox R1 Max',
      premium: 'All models',
      business: 'All models',
      max: 'All models',
    },
  },
  {
    label: 'Beyond included',
    aiUsageBilling: true,
    values: {
      free: 'Upgrade to continue',
      premium: 'Credits or usage billing',
      business: 'Credits or usage billing',
      max: 'Credits or usage billing',
    },
  },
  { label: 'Active routines', values: PLAN_ACTIVE_ROUTINES },
  {
    label: 'Onboarding',
    values: {
      free: 'Self-serve',
      premium: 'Self-serve',
      business: 'White-glove',
      max: 'White-glove',
    },
  },
  {
    label: 'Storage',
    values: {
      free: '5 GB',
      premium: '100 GB',
      business: '500 GB',
      max: '1 TB',
    },
  },
];

/** AI usage rows appear only while usage billing is enabled. */
export function planFeatures(aiUsageBilling: boolean): PlanFeature[] {
  return [
    { label: 'AI usage', values: PLAN_USAGE_LABELS, aiUsageBilling: true },
    ...PLAN_FEATURE_ROWS,
  ].filter((row) => !row.aiUsageBilling || aiUsageBilling);
}
