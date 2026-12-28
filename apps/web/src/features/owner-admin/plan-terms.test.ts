import { describe, expect, it } from 'vitest';
import {
  type OwnerPlan,
  planConsequences,
  planDraft,
  planForm,
  TERABYTE,
} from './plan-terms';

const MAX_STORAGE = 100 * TERABYTE;
const plan = (terms: Partial<OwnerPlan['terms']> = {}): OwnerPlan => ({
  tier: 'business',
  sale: 'open',
  built_in: {
    monthly_price_cents: 9000,
    annual_price_per_month_cents: 8000,
    max_active_routines: 3000,
    storage_quota_bytes: TERABYTE,
  },
  terms: { revision: 4, sale_closed: false, ...terms },
});

describe('planDraft', () => {
  it('leaves empty fields out, so the built-in values stay', () => {
    const source = plan();
    const form = { ...planForm(source), benefits: ' Первое \n\nВторое' };
    const draft = planDraft(source, form, MAX_STORAGE);
    expect(draft).toEqual({
      ok: true,
      input: expect.objectContaining({
        tier: 'business',
        expected_revision: 4,
        benefits: ['Первое', 'Второе'],
        monthly_price_cents: undefined,
        max_active_routines: undefined,
      }),
    });
  });

  it('turns dollars and terabytes into cents and bytes', () => {
    const source = plan();
    const form = { ...planForm(source), monthlyPrice: '19,99', storageTb: '2' };
    expect(planDraft(source, form, MAX_STORAGE)).toEqual({
      ok: true,
      input: expect.objectContaining({
        monthly_price_cents: 1999,
        storage_quota_bytes: 2 * TERABYTE,
      }),
    });
  });

  it.each([
    { monthlyPrice: '0' },
    { monthlyPrice: '12.345' },
    { annualPrice: 'abc' },
    { routines: '1.5' },
    { storageTb: '0.5' },
    { storageTb: '101' },
    { benefits: Array.from({ length: 13 }, (_, i) => `b${i}`).join('\n') },
  ])('refuses %o', (change) => {
    const source = plan();
    const form = { ...planForm(source), ...change };
    expect(planDraft(source, form, MAX_STORAGE).ok).toBe(false);
  });

  it('refuses a save that changes nothing', () => {
    const source = plan({ benefits: ['Одно'], monthly_price_cents: 1999 });
    expect(planDraft(source, planForm(source), MAX_STORAGE).ok).toBe(false);
  });
});

describe('planConsequences', () => {
  it('warns about a price only while it is not the charged one', () => {
    const form = planForm(plan());
    expect(planConsequences(plan(), { ...form, monthlyPrice: '90' })).toEqual(
      []
    );
    expect(
      planConsequences(plan(), { ...form, monthlyPrice: '95' })
    ).toHaveLength(1);
  });
});
