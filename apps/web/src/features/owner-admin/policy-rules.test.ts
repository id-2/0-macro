import { describe, expect, it } from 'vitest';
import {
  comparePolicies,
  describeRule,
  type PolicyRule,
  reassignedPersonalRule,
  removedPersonalRules,
} from './policy-rules';

const cap = (value: number | string): PolicyRule => ({
  id: 'cap',
  level: 'plan',
  subject: 'pro',
  limits: [{ period: 'day', metric: 'requests', value }],
});

describe('comparePolicies', () => {
  it('finds a changed limit but ignores the order of rules and keys', () => {
    const other: PolicyRule = { id: 'other', level: 'base', access: 'deny' };
    const reordered: PolicyRule = {
      access: 'deny',
      level: 'base',
      id: 'other',
    };

    const difference = comparePolicies(
      { time_zone: 'UTC', rules: [cap(10), other] },
      { rules: [reordered, cap(0)], time_zone: 'UTC' }
    );

    expect(difference).toEqual({
      added: [],
      removed: [],
      changed: [{ before: cap(10), after: cap(0) }],
      otherParts: false,
    });
  });

  it('reports a renamed rule as one removed and one added', () => {
    const renamed = { ...cap(10), id: 'cap-2' };

    const difference = comparePolicies(
      { rules: [cap(10)] },
      { rules: [renamed] }
    );

    expect(difference.removed).toEqual([cap(10)]);
    expect(difference.added).toEqual([renamed]);
  });

  it('notices a change outside the rules', () => {
    const difference = comparePolicies(
      { rules: [], models: ['a'] },
      { rules: [], models: ['a', 'b'] }
    );

    expect(difference.otherParts).toBe(true);
  });
});

describe('personal rules', () => {
  const personal: PolicyRule = {
    id: 'one-person',
    level: 'account',
    subject: 'a',
    account_id: 'a',
  };

  it('names only removed personal rules, which the server would restore', () => {
    expect(
      removedPersonalRules({ rules: [cap(10), personal] }, { rules: [] })
    ).toEqual(['one-person']);
  });

  it('finds a personal rule moved to another person, not an edited limit', () => {
    const before = { rules: [cap(10), personal] };

    expect(
      reassignedPersonalRule(before, {
        rules: [
          { ...cap(10), subject: 'free' },
          { ...personal, account_id: undefined, access: 'free' },
        ],
      })
    ).toBe('one-person');
    expect(
      reassignedPersonalRule(before, {
        rules: [cap(0), { ...personal, access: 'free' }],
      })
    ).toBeUndefined();
  });
});

describe('describeRule', () => {
  it('keeps zero, inherited and unlimited apart', () => {
    const texts = [0, 'inherit', 'unlimited'].map(
      (value) => describeRule(cap(value))[0]
    );

    expect(new Set(texts).size).toBe(3);
  });
});
