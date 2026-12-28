import { clearComposerStorage } from '@core/auth/clear-composer-storage';
import { userScopedStorageKey } from '@core/util/userScopedStorage';
import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
import { createFeedbackStore, discardLibraryDelivery } from '../feedback-store';
import {
  acknowledge,
  HISTORY_LIMIT,
  type Observation,
  observeReplies,
  parseFeedback,
  preferences,
  type Sample,
  selection,
  summarize,
} from './feedback';
import {
  appendRequestCards,
  beforeLibrary,
  requestPack,
} from './request-library';

const choice = {
  workflow: 'W013',
  intent: 'P075',
  cards: ['P076', 'R025', 'W013'],
  values: { ticket_text: 'private field' },
};
const attempt: Sample = {
  workflow: choice.workflow,
  intent: choice.intent,
  cards: choice.cards,
  attempt: 'one',
  json: true,
  outcome: 'sending',
};
const receipt = { sessionId: 'chat', actionId: 'action', queued: true };
const waiting = acknowledge([attempt], attempt.attempt, receipt);
const prompt: Observation = {
  agentSessionId: 'chat',
  author: { kind: 'user', userId: 'me' },
  turn: 3,
  requestId: 'action',
  pending: false,
  stop: null,
  postedAt: '2026-01-01T00:00:00Z',
  parts: [{ kind: 'text', text: 'private prompt' }],
};
const reply: Observation = {
  ...prompt,
  author: { kind: 'agent' },
  requestId: null,
  stop: { kind: 'end_turn' },
  postedAt: '2026-01-01T00:00:02Z',
  parts: [{ kind: 'text', text: '{"private":"answer"}' }],
};
const observe = (...messages: Observation[]) =>
  observeReplies(waiting, 'me', 'chat', messages);
const completed = observe(prompt, reply).rows[0];
const good: Sample = { ...completed, vote: 'helpful' };

function pack(workflow = 'W013', draft = '') {
  const result = requestPack(workflow, draft);
  if (!result) throw new Error(workflow);
  return result;
}

describe('suggestion feedback', () => {
  it('rejects malformed storage and invalid catalog IDs', () => {
    expect(parseFeedback('{').rows).toEqual([]);
    expect(selection(choice)).toEqual(choice);
    expect(selection({ ...choice, cards: ['free text'] })).toBeUndefined();
    expect(selection({ ...choice, cards: ['P075', 'P076'] })).toBeUndefined();
    const rows = [{ ...attempt, vote: 'helpful' }, null, good];
    expect(parseFeedback(JSON.stringify({ rows })).rows).toEqual([good]);
  });

  it('bounds history to recent sends', () => {
    const rows = Array.from({ length: HISTORY_LIMIT + 2 }, (_, i) => ({
      ...attempt,
      attempt: String(i),
    }));
    expect(parseFeedback(JSON.stringify({ rows })).rows).toEqual(rows.slice(2));
  });

  it('deduplicates receipts and accepts a successful retry', () => {
    const rejected = acknowledge([attempt], 'one', undefined);
    expect(summarize(rejected).rejected).toBe(1);
    expect(acknowledge(rejected, 'one', receipt)).toEqual(waiting);
    expect(acknowledge(waiting, 'one', undefined)).toBe(waiting);
    const duplicate = { ...attempt, attempt: 'two' };
    expect(acknowledge([...waiting, duplicate], 'two', receipt)).toEqual(
      waiting
    );
    expect(acknowledge([], 'one', receipt)).toEqual([]);
  });

  it('requires a confirmed user action and its own completed turn', () => {
    for (const messages of [
      [reply],
      [prompt, { ...reply, pending: true }],
      [prompt, { ...reply, stop: null }],
      [prompt, { ...reply, turn: 4 }],
      [prompt, { ...reply, agentSessionId: 'other' }],
      [{ ...prompt, requestId: 'other' }, reply],
      [{ ...prompt, pending: true }, reply],
    ]) {
      expect(observe(...messages).rows).toBe(waiting);
      expect(observe(...messages).ratings.size).toBe(0);
    }
    expect(observeReplies(waiting, 'other', 'chat', [prompt, reply]).rows).toBe(
      waiting
    );
  });

  it('measures the matching turn once, even if loaded out of order', () => {
    const result = observe(reply, prompt);
    expect(result.ratings.get(3)).toEqual(completed);
    expect(summarize(result.rows)).toMatchObject({
      accepted: 1,
      queued: 1,
      completed: 1,
      meanMs: 2000,
      valid: 1,
      rated: 0,
    });
    expect(observeReplies([good], 'me', 'chat', [prompt, reply]).rows).toEqual([
      good,
    ]);
    expect(JSON.stringify(result.rows)).not.toContain('private');
  });

  it('omits unknown durations and measures JSON syntax only on request', () => {
    const bad = { ...reply, parts: prompt.parts, postedAt: null };
    expect(summarize(observe(prompt, bad).rows)).toMatchObject({
      timed: 0,
      json: 1,
      valid: 0,
    });
    const plain = [{ ...waiting[0], json: false }];
    const result = observeReplies(plain, 'me', 'chat', [prompt, reply]);
    expect(summarize(result.rows).json).toBe(0);
  });

  it('keeps interruption separate from a negative rating', () => {
    const stopped = observe(prompt, { ...reply, stop: { kind: 'cancelled' } });
    expect(stopped.ratings.size).toBe(0);
    expect(summarize(stopped.rows)).toMatchObject({
      interrupted: 1,
      completed: 0,
      rated: 0,
      timed: 0,
      json: 0,
    });
  });

  it('promotes a positively rated alternative only within its intent', () => {
    expect([...preferences(pack(), [good], '')]).toEqual(['P076']);
    expect(preferences(pack(), [completed], '').size).toBe(0);
    expect(preferences(pack(), [good], 'P075').size).toBe(0);
    expect(preferences(pack('W001'), [good], '').size).toBe(0);
    const other = { ...good, intent: 'P077' };
    expect(preferences(pack(), [other], '').size).toBe(0);
    const bad: Sample = { ...good, attempt: 'two', vote: 'unhelpful' };
    expect(preferences(pack(), [good, bad], '').size).toBe(0);
    expect(preferences(pack(), [good, bad, good], '').size).toBe(1);
  });

  it('does not let history select a change prompt for an inspection', () => {
    const review = pack('W007', 'Review PR for merge conflicts');
    const row = { ...good, workflow: 'W007', intent: 'P029', cards: ['P038'] };
    expect(preferences(review, [row], '').size).toBe(0);
  });

  it('keeps the undo boundary after a previous addition was edited', () => {
    const data = pack();
    const prior = appendRequestCards('', { rule: data.rule[0] }, {}) + ' edit';
    const next = appendRequestCards(prior, { metric: data.metric[0] }, {});
    expect(beforeLibrary(next, prior.length)).toBe(prior);
  });
});

function stores() {
  localStorage.clear();
  return createRoot((dispose) => ({
    first: createFeedbackStore(() => 'me'),
    second: createFeedbackStore(() => 'me'),
    other: createFeedbackStore(() => 'other'),
    dispose,
  }));
}

describe('local suggestion history', () => {
  it('keeps votes reversible, account scoped and free of text', () => {
    const { first, second, other, dispose } = stores();
    first.begin(choice, true)?.(receipt);
    const rows = observeReplies(second.data().rows, 'me', 'chat', [
      prompt,
      reply,
    ]);
    second.settle(rows.rows);
    const id = first.data().rows[0].attempt;
    first.vote(id, 'unhelpful');
    second.vote(id, 'helpful');
    expect(summarize(first.data().rows)).toMatchObject({
      helpful: 1,
      rated: 1,
    });
    expect(other.data().rows.length).toBe(0);
    const key = userScopedStorageKey('request-options:feedback:v1', 'me');
    expect(localStorage.getItem(key)).not.toContain('private');
    second.vote(id, undefined);
    expect(summarize(first.data().rows).rated).toBe(0);
    clearComposerStorage();
    expect(first.data().rows.length).toBe(0);
    expect(localStorage.getItem(key)).toBeNull();
    dispose();
  });

  it('handles late receipts and queue edits during pause', () => {
    const { first, second, dispose } = stores();
    const receiptForFirst = first.begin(choice, false);
    second.pause(true);
    expect(first.begin(choice, false)).toBeUndefined();
    receiptForFirst?.(receipt);
    expect(first.data().rows[0].outcome).toBe('waiting');
    discardLibraryDelivery('me', 'chat', 'action');
    second.pause(false);
    expect(summarize(first.data().rows).discarded).toBe(1);
    dispose();
  });

  it('never resurrects a cleared attempt', () => {
    const { first, second, dispose } = stores();
    const deliver = first.begin(choice, false);
    second.reset();
    deliver?.(receipt);
    expect(first.data().rows.length).toBe(0);
    dispose();
  });
});
