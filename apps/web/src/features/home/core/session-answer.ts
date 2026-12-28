import type { SessionOutcome } from './session-outcome';

/** Where the person's answer is. `sent` lasts until the session has a result. */
export type AnswerPhase = 'idle' | 'sending' | 'sent' | 'failed' | 'moved_on';

/** The last answer the person gave in this session, if any. */
type LastAnswer = {
  status: 'idle' | 'pending' | 'error' | 'success';
  result?: 'sent' | 'moved_on';
  /** The message it answered. */
  messageKey?: string;
};

/** What to say about the last answer beside the outcome shown now. */
export function answerPhase(
  answer: LastAnswer,
  outcome: Pick<SessionOutcome, 'kind' | 'messageKey'> | undefined
): AnswerPhase {
  if (answer.status === 'idle') return 'idle';
  if (answer.status === 'pending') return 'sending';
  if (answer.result === 'moved_on') return 'moved_on';
  const same = outcome?.messageKey === answer.messageKey;
  if (answer.status === 'error') return same ? 'failed' : 'idle';
  // The history still ends with the answered message, or with the answer.
  return same || outcome?.kind === 'working' ? 'sent' : 'idle';
}

/** The sessions to review: those that wait for the person first. */
export function toReview<T extends { waiting: boolean }>(
  sessions: readonly T[],
  settings: { waiting?: boolean; finished?: boolean; rows?: number }
): T[] {
  const waiting = settings.waiting
    ? sessions.filter((session) => session.waiting)
    : [];
  const finished = settings.finished
    ? sessions.filter((session) => !session.waiting)
    : [];
  return [...waiting, ...finished].slice(0, settings.rows);
}
