import { err, ok } from 'neverthrow';
import { describe, expect, it } from 'vitest';
import {
  ACCOUNT_DELETION_FEEDBACK_MAX_LENGTH,
  buildAccountDeletionFeedbackPayload,
  performAccountDeletion,
} from './account-deletion-feedback';

describe('buildAccountDeletionFeedbackPayload', () => {
  it('normalizes an unanswered survey', () => {
    expect(buildAccountDeletionFeedbackPayload(undefined, '   ')).toEqual({
      reason: 'not_provided',
    });
  });

  it('trims feedback and preserves the selected reason', () => {
    expect(
      buildAccountDeletionFeedbackPayload(
        'missing_features',
        '  I need offline access.  '
      )
    ).toEqual({
      reason: 'missing_features',
      feedback: 'I need offline access.',
    });
  });

  it('limits feedback to the maximum PostHog property length', () => {
    const feedback = 'a'.repeat(ACCOUNT_DELETION_FEEDBACK_MAX_LENGTH + 1);

    expect(buildAccountDeletionFeedbackPayload('other', feedback)).toEqual({
      reason: 'other',
      feedback: 'a'.repeat(ACCOUNT_DELETION_FEEDBACK_MAX_LENGTH),
    });
  });
});

describe('performAccountDeletion', () => {
  it('captures feedback before deleting and logs out after success', async () => {
    const calls: string[] = [];

    const outcome = await performAccountDeletion({
      captureFeedback: () => calls.push('capture-feedback'),
      deleteUser: async () => {
        calls.push('delete-user');
        return ok(null);
      },
      logout: async () => {
        calls.push('logout');
      },
    });

    expect(outcome).toBe('deleted');
    expect(calls).toEqual(['capture-feedback', 'delete-user', 'logout']);
  });

  it('does not log out when account deletion fails', async () => {
    const calls: string[] = [];

    const outcome = await performAccountDeletion({
      captureFeedback: () => calls.push('capture-feedback'),
      deleteUser: async () => {
        calls.push('delete-user');
        return err([{ code: 'SERVER_ERROR' }]);
      },
      logout: async () => {
        calls.push('logout');
      },
    });

    expect(outcome).toBe('failed');
    expect(calls).toEqual(['capture-feedback', 'delete-user']);
  });

  it('keeps the last administrator signed in and says why', async () => {
    let loggedOut = false;

    const outcome = await performAccountDeletion({
      captureFeedback: () => {},
      deleteUser: async () => err([{ code: 'CONFLICT' }]),
      logout: async () => {
        loggedOut = true;
      },
    });

    expect(outcome).toBe('last_admin');
    expect(loggedOut).toBe(false);
  });
});
