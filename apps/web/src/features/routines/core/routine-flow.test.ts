import { expect, it } from 'vitest';
import { makeFlowBinding, projectRoutine, runStepNodeId } from './routine-flow';

const version = { scheduleId: 's', revision: 7 };
const steps = [
  { kind: 'code', id: 'tmp', title: 'Read', output: 'out', source: 'SECRET' },
  { kind: 'agent', id: 'tmp2', instructions: 'PRIVATE', tools: ['internal'] },
] as const;
const routine = { ...version, name: 'Board', steps };
const binding = makeFlowBinding(version, ['a', 'b']);

it('projects order without exporting instructions or source', () => {
  const graph = projectRoutine(routine, binding, 'AI');
  expect(graph).toEqual({
    id: 's',
    name: 'Board',
    entryNodeId: 'a',
    nodes: [
      { id: 'a', kind: 'step', label: 'Read' },
      { id: 'b', kind: 'step', label: 'AI' },
    ],
    edges: [{ from: 'a', to: 'b' }],
  });
});
it('ignores new client IDs after reload and preserves the binding', () => {
  const fresh = steps.map((step, i) => ({ ...step, id: String(i) }));
  expect(
    projectRoutine(
      { ...routine, steps: fresh },
      JSON.parse(JSON.stringify(binding)),
      'AI'
    )
  ).toEqual(projectRoutine(routine, binding, 'AI'));
  const ids = ['first'];
  const copy = makeFlowBinding(version, ids);
  ids[0] = 'bad';
  expect(runStepNodeId(copy, version, '0')).toBe('first');
});
it('never attaches an event from another revision or routine', () => {
  const newer = { ...version, revision: 8 };
  const reordered = makeFlowBinding(newer, ['b', 'a']);
  expect(runStepNodeId(binding, version, '0')).toBe('a');
  expect(runStepNodeId(reordered, newer, '0')).toBe('b');
  expect(runStepNodeId(reordered, version, '0')).toBeUndefined();
  expect(
    runStepNodeId(binding, { ...version, scheduleId: 'other' }, '1')
  ).toBeUndefined();
  expect(() => projectRoutine(routine, reordered, 'AI')).toThrow(
    'stale_binding'
  );
});
it('rejects ambiguous, nested, missing and noncanonical paths', () => {
  for (const path of [
    '',
    '00',
    '+1',
    ' 1',
    '1.0',
    '1e0',
    '2',
    '0/1',
    '0.1',
    '-1',
    '1\n',
    '9007199254740993',
  ])
    expect(runStepNodeId(binding, version, path)).toBeUndefined();
  expect(runStepNodeId(binding, version, '1')).toBe('b');
});
it('rejects partial or ambiguous mappings', () => {
  for (const ids of [[], ['a', 'a'], [' ', 'b']])
    expect(() => makeFlowBinding(version, ids)).toThrow();
  expect(() =>
    projectRoutine(routine, { ...version, nodeIds: ['a'] }, 'AI')
  ).toThrow();
  expect(() => makeFlowBinding({ ...version, revision: -1 }, ['a'])).toThrow();
});
