import { describe, expect, it } from 'vitest';
import {
  countChecks,
  missingReason,
  repositoryName,
  takesReview,
} from './evidence';

describe('countChecks', () => {
  it('counts a conclusion it does not know as failed, and skips skipped runs', () => {
    const runs = [
      'success',
      'success',
      'timed_out',
      'something_new',
      'skipped',
      'neutral',
      null,
      undefined,
    ].map((conclusion) => ({ name: 'check', conclusion }));
    expect(countChecks(runs)).toEqual({ passed: 2, failed: 2, pending: 2 });
  });
});

describe('missingReason', () => {
  it('names a reason only for a group with nothing to show', () => {
    const evidence = {
      missing: [{ group: 'access', reason: 'not_supported' } as const],
    };
    expect(missingReason(evidence, 'access')).toBe('not_supported');
    expect(missingReason(evidence, 'checks')).toBeUndefined();
  });
});

describe('takesReview', () => {
  it('refuses an edited record and a result that may have been replaced', () => {
    expect(takesReview({ verdict: 'tampered' })).toBe(false);
    expect(takesReview({ verdict: 'outdated' })).toBe(false);
    expect(takesReview({ verdict: 'review_required' })).toBe(true);
    expect(takesReview({ verdict: 'approved' })).toBe(true);
  });
});

describe('repositoryName', () => {
  it('keeps the owner and name of a GitHub address', () => {
    expect(repositoryName('https://github.com/org/repo.git')).toBe('org/repo');
    expect(repositoryName('org/repo')).toBe('org/repo');
  });
});
