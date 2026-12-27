import type {
  AccountDeletionReason,
  AppEvents,
} from '@app/lib/analytics/app-events';
import type { Result } from 'neverthrow';

export const ACCOUNT_DELETION_FEEDBACK_MAX_LENGTH = 500;

export const ACCOUNT_DELETION_REASON_OPTIONS: ReadonlyArray<{
  value: AccountDeletionReason;
  label: string;
}> = [
  { value: 'not_using_enough', label: "I don't use Rox enough" },
  { value: 'missing_features', label: "I'm missing features I need" },
  { value: 'difficult_to_use', label: 'Rox is difficult to use' },
  {
    value: 'bugs_or_performance',
    label: "I've experienced bugs or performance issues",
  },
  { value: 'too_expensive', label: 'Rox is too expensive' },
  {
    value: 'prefer_another_product',
    label: 'I prefer another product',
  },
  {
    value: 'privacy_or_security_concerns',
    label: 'I have privacy or security concerns',
  },
  { value: 'other', label: 'Other' },
];

export function buildAccountDeletionFeedbackPayload(
  reason: AccountDeletionReason | undefined,
  feedback: string
): AppEvents['account_deletion_feedback'] {
  const normalizedFeedback = feedback
    .trim()
    .slice(0, ACCOUNT_DELETION_FEEDBACK_MAX_LENGTH);

  return {
    reason: reason ?? 'not_provided',
    ...(normalizedFeedback ? { feedback: normalizedFeedback } : {}),
  };
}

/** `last_admin`: another administrator has to be added first. */
export type AccountDeletionOutcome = 'deleted' | 'last_admin' | 'failed';

export async function performAccountDeletion(dependencies: {
  captureFeedback: () => void;
  deleteUser: () => Promise<Result<unknown, { code: string }[]>>;
  logout: () => Promise<void>;
}): Promise<AccountDeletionOutcome> {
  dependencies.captureFeedback();

  const result = await dependencies.deleteUser();
  if (result.isErr()) {
    // The service answers 409 to a deletion for this reason alone.
    return result.error.some((error) => error.code === 'CONFLICT')
      ? 'last_admin'
      : 'failed';
  }

  await dependencies.logout();
  return 'deleted';
}
