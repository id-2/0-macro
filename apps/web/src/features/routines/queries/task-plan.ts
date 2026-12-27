import { handleAiUsageLimitError } from '@app/features/paywall/ai-usage-limit-handling';
import { isAiUsageLimitError } from '@app/lib/service-clients/ai-usage-limit';
import { type ResultError, ThrownResultError } from '@core/util/result';
import { Telemetry, type TraceContext } from '@rox-one/observability';
import { scheduledActionClient } from '@service-scheduled-action/client';
import type { InProgressExecution } from '@service-scheduled-action/generated/schemas';
import type { ConfirmAnswer } from '../core/plan-confirmation';
import type { PreviewAnswer, PreviewFailure } from '../core/task-plan';
import { unanswered } from './compose-routine';
import { runRefusalMessage, sponsorshipRefusalMessage } from './run-refusal';
import { getExecutionResource } from './run-resource';

function previewFailure(errors: ResultError<string>[]): PreviewFailure {
  if (errors.some(isAiUsageLimitError)) return 'usage_limit';
  if (errors.some((error) => error.code === 'INVALID_TASK'))
    return 'invalid_task';
  return unanswered(errors) ? 'unanswered' : 'unavailable';
}

/**
 * Ask AI what it would do for a task. The span records how that ended and
 * the task's size, never its words.
 */
export async function previewTaskPlan(
  task: string,
  left: AbortSignal
): Promise<PreviewAnswer> {
  return await Telemetry.span('routine.task_plan.preview', async (span) => {
    span.setAttr('task_plan.task_chars', [...task].length);
    const response = await span.run(() =>
      scheduledActionClient.previewTaskPlan({ task }, left)
    );
    if (response.isOk()) {
      span.setAttr('task_plan.outcome', response.value.outcome);
      return { kind: 'preview', preview: response.value };
    }
    const reason = previewFailure(response.error);
    // Closing the plan aborts its request, which is no failure.
    span.setAttr('task_plan.outcome', left.aborted ? 'left' : reason);
    if (!left.aborted) {
      span.error('Task plan preview failed');
      handleAiUsageLimitError(response.error);
    }
    return { kind: 'failed', reason };
  });
}

/** What the server answers without having started a run. */
const REFUSED = [
  'UNAUTHORIZED',
  'FORBIDDEN',
  'NOT_FOUND',
  'GONE',
  'PLAN_REFUSED',
];

/** What a failed confirmation means for its run. */
export function confirmFailure(error: unknown): ConfirmAnswer {
  if (!(error instanceof ThrownResultError)) return { kind: 'unanswered' };
  const codes = error.errors.map(({ code }) => code);
  if (codes.includes('CONFLICT')) return { kind: 'conflict' };
  const message =
    runRefusalMessage(error) ??
    sponsorshipRefusalMessage(error) ??
    error.errors.find(isAiUsageLimitError)?.message;
  if (message) return { kind: 'refused', message };
  // Anything else may have come after the run started. Confirming again is
  // safe: the same confirmation starts no second run.
  return codes.some((code) => REFUSED.includes(code))
    ? { kind: 'refused' }
    : { kind: 'unanswered' };
}

/** Send a confirmation under the span given, and read its answer. */
export async function confirmPlan(
  scheduleId: string,
  send: (parentSpan: TraceContext) => Promise<InProgressExecution>
): Promise<ConfirmAnswer> {
  return await Telemetry.span('routine.plan.confirm', async (span) => {
    span.setAttr('routine.id', scheduleId);
    let answer: ConfirmAnswer;
    try {
      const execution = await span.run(() => send(Telemetry.captureContext()));
      answer = {
        kind: 'started',
        runId: execution.run_id ?? undefined,
        resource: getExecutionResource(execution),
      };
      if (execution.run_id) span.setAttr('routine.run_id', execution.run_id);
    } catch (error) {
      answer = confirmFailure(error);
      span.error('Routine plan confirmation did not start a run');
    }
    span.setAttr('routine.plan.outcome', answer.kind);
    return answer;
  });
}
