import { describe, expect, it } from 'vitest';
import { answerPhase, toReview } from './session-answer';

describe('answerPhase', () => {
  const answered = { messageKey: 'm1' };

  it('says an answer was sent until the session has a new result', () => {
    const sent = { status: 'success', result: 'sent', ...answered } as const;
    expect(answerPhase(sent, { kind: 'finished', messageKey: 'm1' })).toBe(
      'sent'
    );
    expect(answerPhase(sent, { kind: 'working', messageKey: 'm2' })).toBe(
      'sent'
    );
    expect(answerPhase(sent, { kind: 'finished', messageKey: 'm3' })).toBe(
      'idle'
    );
  });

  it('drops a failure once the result it was about is gone', () => {
    const failed = { status: 'error', ...answered } as const;
    expect(answerPhase(failed, { kind: 'finished', messageKey: 'm1' })).toBe(
      'failed'
    );
    expect(answerPhase(failed, { kind: 'finished', messageKey: 'm2' })).toBe(
      'idle'
    );
  });

  it('still says an outdated answer was not sent beside the new result', () => {
    expect(
      answerPhase(
        { status: 'success', result: 'moved_on', ...answered },
        { kind: 'finished', messageKey: 'm2' }
      )
    ).toBe('moved_on');
  });
});

describe('toReview', () => {
  const sessions = [
    { id: 'a', waiting: false },
    { id: 'b', waiting: true },
    { id: 'c', waiting: false },
  ];
  const ids = (settings: Parameters<typeof toReview>[1]) =>
    toReview(sessions, settings).map(({ id }) => id);

  it('lists waiting sessions first and keeps to the chosen number', () => {
    expect(ids({ waiting: true, finished: true, rows: 2 })).toEqual(['b', 'a']);
  });

  it('leaves out what the settings turn off', () => {
    expect(ids({ waiting: false, finished: true, rows: 5 })).toEqual([
      'a',
      'c',
    ]);
    expect(ids({ waiting: false, finished: false, rows: 5 })).toEqual([]);
  });
});
