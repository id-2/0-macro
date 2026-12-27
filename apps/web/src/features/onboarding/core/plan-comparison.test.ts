import {
  FREE_DEFAULT_MODEL,
  MODEL_PRETTYNAME,
} from '@core/component/AI/constant/model';
import { describe, expect, it } from 'vitest';
import { PLAN_COMPARISON } from './plan-comparison';

describe('PLAN_COMPARISON', () => {
  it('names the model the backend gives the free plan', () => {
    const models = PLAN_COMPARISON.find((row) => row.feature === 'AI models');
    expect(models?.values.free).toBe(MODEL_PRETTYNAME[FREE_DEFAULT_MODEL]);
  });
});
