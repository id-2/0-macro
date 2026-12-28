import { expect, it } from 'vitest';
import { stepsByNode } from './flow-history';

const binding = { scheduleId: 'test', revision: 2, nodeIds: ['a', 'b'] };
const agent = { kind: 'agent' as const, path: '0', error: 'Failed' };
const record = { revision: 2, steps: [agent] };
it('ignores unversioned, stale and unrelated records', () => {
  for (const revision of [1, 3, undefined])
    expect(stepsByNode(binding, 'test', { ...record, revision }).size).toBe(0);
  expect(stepsByNode(binding, 'other', record).size).toBe(0);
});
it('attaches only an unambiguous canonical path', () => {
  const steps = stepsByNode(binding, 'test', {
    revision: 2,
    steps: [agent, { ...agent, path: '1.0' }, { ...agent, path: '01' }],
  });
  expect([...steps]).toEqual([['a', agent]]);
  expect(
    stepsByNode(binding, 'test', { revision: 2, steps: [agent, agent, agent] })
      .size
  ).toBe(0);
});
