import { z } from 'zod';

const PLAN_TERMS_PAGE = z.object({
  plans: z.array(
    z.object({
      tier: z.enum(['free', 'premium', 'business', 'max']),
      sale: z.string(),
      built_in: z.object({
        monthly_price_cents: z.number(),
        annual_price_per_month_cents: z.number().nullish(),
        max_active_routines: z.number(),
        storage_quota_bytes: z.number(),
        included_ai_cents: z.number().nullish(),
      }),
      terms: z.object({
        revision: z.number(),
        description: z.string().nullish(),
        benefits: z.array(z.string()).nullish(),
        sale_closed: z.boolean(),
        monthly_price_cents: z.number().nullish(),
        annual_price_per_month_cents: z.number().nullish(),
        max_active_routines: z.number().nullish(),
        storage_quota_bytes: z.number().nullish(),
      }),
      changed_at: z.string().nullish(),
      people: z.object({ total: z.number(), assigned: z.number() }).nullish(),
    })
  ),
  storage_max_bytes: z.number(),
  generated_at: z.string(),
});

export type PlanTermsPage = z.infer<typeof PLAN_TERMS_PAGE>;
export type OwnerPlan = PlanTermsPage['plans'][number];

export const parsePlanTerms = (page: unknown): PlanTermsPage =>
  PLAN_TERMS_PAGE.parse(page);

export const TERABYTE = 1_000_000_000_000;

/** The editor's fields as typed. An empty one keeps the built-in value. */
export type PlanForm = {
  description: string;
  /** One benefit per line. */
  benefits: string;
  saleClosed: boolean;
  monthlyPrice: string;
  annualPrice: string;
  routines: string;
  storageTb: string;
};

const scaled = (value: number | null | undefined, unit: number): string =>
  typeof value === 'number' ? String(value / unit) : '';

export function planForm({ terms }: OwnerPlan): PlanForm {
  return {
    description: terms.description ?? '',
    benefits: (terms.benefits ?? []).join('\n'),
    saleClosed: terms.sale_closed,
    monthlyPrice: scaled(terms.monthly_price_cents, 100),
    annualPrice: scaled(terms.annual_price_per_month_cents, 100),
    routines: scaled(terms.max_active_routines, 1),
    storageTb: scaled(terms.storage_quota_bytes, TERABYTE),
  };
}

const MAX_BENEFITS = 12;
const MAX_BENEFIT_LENGTH = 120;
const MAX_DESCRIPTION_LENGTH = 300;
const MAX_PRICE_CENTS = 1_000_000;
const MAX_ROUTINES = 100_000;

/** A number in the wire's unit, `undefined` for an empty field, or `NaN`. */
function amount(raw: string, unit: number): number | undefined {
  const text = raw.trim().replace(',', '.');
  if (!text) return undefined;
  const value = Number(text) * unit;
  const whole = Math.round(value);
  // 12.345 dollars has no cents to stand for it; 0.1 + 0.2 noise does not count.
  return Math.abs(value - whole) < 1e-3 ? whole : Number.NaN;
}

const outside = (value: number | undefined, min: number, max: number) =>
  value !== undefined && !(value >= min && value <= max);

export type PlanDraft =
  | { ok: true; input: Record<string, unknown> }
  | { ok: false; error: string };

const refuse = (error: string): PlanDraft => ({ ok: false, error });

/** The command that saves the form, or why the server would refuse it. */
export function planDraft(
  plan: OwnerPlan,
  form: PlanForm,
  storageMaxBytes: number
): PlanDraft {
  const description = form.description.trim() || undefined;
  const benefits = form.benefits
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean);
  const monthly = amount(form.monthlyPrice, 100);
  const annual = amount(form.annualPrice, 100);
  const routines = amount(form.routines, 1);
  const storage = amount(form.storageTb, TERABYTE);

  if ([...(description ?? '')].length > MAX_DESCRIPTION_LENGTH)
    return refuse(`Описание длиннее ${MAX_DESCRIPTION_LENGTH} знаков.`);
  if (benefits.length > MAX_BENEFITS)
    return refuse(`Преимуществ больше ${MAX_BENEFITS}.`);
  if (benefits.some((line) => [...line].length > MAX_BENEFIT_LENGTH))
    return refuse(`Преимущество длиннее ${MAX_BENEFIT_LENGTH} знаков.`);
  if (
    outside(monthly, 1, MAX_PRICE_CENTS) ||
    outside(annual, 1, MAX_PRICE_CENTS)
  )
    return refuse('Цена: от 0,01 до 10 000 $, не больше двух знаков дроби.');
  if (outside(routines, 1, MAX_ROUTINES))
    return refuse('Активные автоматизации: целое число от 1 до 100 000.');
  if (outside(storage, plan.built_in.storage_quota_bytes, storageMaxBytes))
    return refuse(
      `Хранилище: от ${plan.built_in.storage_quota_bytes / TERABYTE} до ${storageMaxBytes / TERABYTE} ТБ. Меньше встроенного задать нельзя: это место уже есть у всех.`
    );

  const next = {
    description,
    benefits,
    sale_closed: form.saleClosed,
    monthly_price_cents: monthly,
    annual_price_per_month_cents: annual,
    max_active_routines: routines,
    storage_quota_bytes: storage,
  };
  const { terms } = plan;
  const unchanged =
    (terms.description ?? undefined) === description &&
    (terms.benefits ?? []).join('\n') === benefits.join('\n') &&
    terms.sale_closed === form.saleClosed &&
    (terms.monthly_price_cents ?? undefined) === monthly &&
    (terms.annual_price_per_month_cents ?? undefined) === annual &&
    (terms.max_active_routines ?? undefined) === routines &&
    (terms.storage_quota_bytes ?? undefined) === storage;
  if (unchanged) return refuse('Измените хотя бы одно поле.');
  return {
    ok: true,
    input: {
      action: 'save_terms',
      tier: plan.tier,
      expected_revision: terms.revision,
      ...next,
    },
  };
}

/** What saving means for people, said before the check. */
export function planConsequences(plan: OwnerPlan, form: PlanForm): string[] {
  const { built_in: builtIn, terms } = plan;
  const differs = (raw: string, charged: number | null | undefined) => {
    const cents = amount(raw, 100);
    return cents !== undefined && cents !== (charged ?? undefined);
  };
  const notes: string[] = [];
  if (form.saleClosed && !terms.sale_closed)
    notes.push(
      'Тариф нельзя будет купить или выбрать. У тех, кто уже на нём, ничего не изменится.'
    );
  if (!form.saleClosed && terms.sale_closed)
    notes.push('Тариф снова можно будет купить и выбрать.');
  if (
    differs(form.monthlyPrice, builtIn.monthly_price_cents) ||
    differs(form.annualPrice, builtIn.annual_price_per_month_cents)
  )
    notes.push(
      'Новая цена ещё не заведена в платёжной системе. Пока её там нет, тариф снимается с продажи, а действующие подписчики платят прежнюю цену.'
    );
  if (
    (amount(form.routines, 1) ?? null) !== (terms.max_active_routines ?? null)
  )
    notes.push(
      'Новый предел автоматизаций проверяется при следующем включении. Уже включённые не остановятся.'
    );
  if (
    (amount(form.storageTb, TERABYTE) ?? null) !==
    (terms.storage_quota_bytes ?? null)
  )
    notes.push(
      'Место прибавится, когда человек откроет страницу своего аккаунта или начнёт загрузку с проверкой места. Уже выданное место не уменьшается.'
    );
  return notes;
}
