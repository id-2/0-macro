import type { RoutineTriggerDraft } from './routine-triggers';

/** The scheduler's rules for a bot's routine, which no response carries:
 *  `MAX_QUEUED_EVENTS` and `FAILURES_BEFORE_STOP` in its `run_lifecycle`. */
const MOST_WAITING_EVENTS = 20;
const FAILURES_BEFORE_STOP = 3;

/** A rule that keeps a routine from running more often. */
export type FrequencyLimit = {
  kind: 'one' | 'events' | 'failures';
  count: number;
};

/** The rules that hold for a bot's routine with these triggers. */
export function frequencyLimits(
  triggers: readonly Pick<RoutineTriggerDraft, 'kind'>[]
): FrequencyLimit[] {
  const limits: FrequencyLimit[] = [{ kind: 'one', count: 1 }];
  if (triggers.some(({ kind }) => kind === 'event'))
    limits.push({ kind: 'events', count: MOST_WAITING_EVENTS });
  limits.push({ kind: 'failures', count: FAILURES_BEFORE_STOP });
  return limits;
}
