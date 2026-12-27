import { t } from '@app/lib/i18n';
import { type ResultError, ThrownResultError } from '@core/util/result';
import { err, ok } from 'neverthrow';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { confirmFailure, confirmPlan, previewTaskPlan } from './task-plan';

const preview = vi.hoisted(() => vi.fn());
const usageLimit = vi.hoisted(() => vi.fn());
vi.mock('@service-scheduled-action/client', () => ({
  scheduledActionClient: { previewTaskPlan: preview },
}));
vi.mock('@app/features/paywall/ai-usage-limit-handling', () => ({
  handleAiUsageLimitError: usageLimit,
}));

const failure = (code: string) =>
  new ThrownResultError([{ code, message: code }]);

beforeEach(() => vi.clearAllMocks());

describe('asking for a task’s plan', () => {
  it.each([
    ['INVALID_TASK', 'invalid_task'],
    ['NETWORK_ERROR', 'unanswered'],
    ['HTTP_ERROR', 'unavailable'],
  ])('reads %s as %s', async (code, reason) => {
    preview.mockResolvedValue(err([{ code, message: code }]));
    expect(await previewTaskPlan('Task', new AbortController().signal)).toEqual(
      { kind: 'failed', reason }
    );
  });

  it('passes a question through and stays quiet once left', async () => {
    const question = { outcome: 'clarification', question: 'Which one?' };
    preview.mockResolvedValueOnce(ok(question));
    const left = new AbortController();
    expect(await previewTaskPlan('Task', left.signal)).toEqual({
      kind: 'preview',
      preview: question,
    });
    left.abort();
    preview.mockResolvedValueOnce(err([{ code: 'ABORTED', message: '' }]));
    await previewTaskPlan('Task', left.signal);
    expect(usageLimit).not.toHaveBeenCalled();
  });
});

describe('a confirmation’s answer', () => {
  it('names the run it started', async () => {
    const answer = await confirmPlan('routine-1', async () => ({
      action_id: 'routine-1',
      chat_id: null,
      resource: null,
      run_id: 'record-1',
    }));
    expect(answer).toEqual({ kind: 'started', runId: 'record-1' });
  });

  it('says why its payer’s consent stopped it', () => {
    const refusal = (reason: string) =>
      confirmFailure(
        new ThrownResultError([
          { code: 'SPONSORSHIP', message: 'Paused.', reason } as ResultError,
        ])
      );
    expect(refusal('missing_consent')).toEqual({
      kind: 'refused',
      message: t('taskPlan.payment_missing_consent'),
    });
    expect(refusal('newer_reason')).toEqual({
      kind: 'refused',
      message: 'Paused.',
    });
  });

  it('says a run didn’t start only when the server said so', () => {
    expect(confirmFailure(failure('CONFLICT')).kind).toBe('conflict');
    expect(confirmFailure(failure('FORBIDDEN')).kind).toBe('refused');
    expect(confirmFailure(failure('PLAN_REFUSED')).kind).toBe('refused');
    expect(confirmFailure(failure('HTTP_ERROR')).kind).toBe('unanswered');
    expect(confirmFailure(failure('NETWORK_ERROR')).kind).toBe('unanswered');
    expect(confirmFailure(failure('SERVER_ERROR')).kind).toBe('unanswered');
    expect(confirmFailure(new Error('gone')).kind).toBe('unanswered');
  });
});
