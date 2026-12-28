import {
  FREE_DEFAULT_MODEL,
  MODEL_PRETTYNAME,
} from '@core/component/AI/constant/model';
import { describe, expect, it } from 'vitest';
import { planComparison } from './plan-comparison';

describe('planComparison', () => {
  it('names the model the backend gives the free plan', () => {
    expect(planComparison().map((row) => row.values.free)).toContain(
      MODEL_PRETTYNAME[FREE_DEFAULT_MODEL]
    );
  });
});
