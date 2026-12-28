import { describe, expect, it } from 'vitest';
import { requestPack } from './request-library';
import { matchRequest } from './request-routing';

function suggested(draft: string) {
  const [match] = matchRequest(draft);
  const pack = match && requestPack(match.id, draft);
  if (!pack || match.id !== 'W007') throw new Error(draft);
  return pack;
}

describe('pull request scope', () => {
  it.each([
    'Review PR #42 for merge conflicts',
    'Review the open pull request for merge conflicts',
    'Review PR #42 and explain how to resolve merge conflicts',
    'Review PR #42 for release notes and regressions',
    'Review PR #42 for merge conflicts, do not open a PR',
    'Проверь PR на конфликты слияния',
    'Проведи ревью по тикету с release notes',
    'Ревью PR P036',
    'Review PR #42: does this implement issue 123?',
    'Review PR #42: how can we fix merge conflicts?',
    'Review PR #42 and do not resolve merge conflicts',
    'Проверь PR и не исправляй конфликты',
    'Как устранить конфликты в PR?',
    'Реализует ли этот PR задачу из описания?',
    'What does this PR implement?',
  ])('keeps every alternative read-only for %s', (draft) => {
    const pack = suggested(draft);
    expect(pack.prompt[0].id).toBe('P029');
    for (const card of pack.prompt) {
      expect(['P029', 'P028', 'P060']).toContain(card.id);
    }
    expect(pack.workflow[0].text).toContain('Не менять код');
    expect(pack.checklist.map((c) => c.id)).not.toContain('C005');
  });

  it.each(['Check CI for merge conflicts', 'Проверь статус CI по тикету'])(
    'limits the task to inspection for %s',
    (draft) => {
      const pack = suggested(draft);
      expect(pack.prompt.map((c) => c.id)).toEqual(['P133']);
      expect(pack.workflow[0].text).toContain('Не запускать задания');
      expect(pack.checklist.map((c) => c.id)).not.toContain('C005');
    }
  );

  it.each([
    ['Review changes and open a PR', 'P038'],
    ['Проверь CI и подготовь PR', 'P038'],
    ['Review PR and resolve merge conflicts', 'P036'],
    ['Проверь PR и устрани конфликты', 'P036'],
    ['Review PR and implement issue 42', 'P018'],
    ['Проведи ревью и исправь замечания', 'P018'],
  ])('preserves explicit actions for %s', (draft, expected) => {
    const pack = suggested(draft);
    expect(pack.prompt[0].id).toBe(expected);
    expect(pack.workflow[0]).toEqual(suggested('Create a PR').workflow[0]);
  });
});
