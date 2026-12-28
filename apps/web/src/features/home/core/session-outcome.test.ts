import type { FoldedMessage } from '@service-agent-fold/generated/types';
import { describe, expect, it } from 'vitest';
import {
  canAnswer,
  MAX_NEXT_STEPS,
  readNextSteps,
  sessionOutcome,
  stepList,
} from './session-outcome';

type Part = FoldedMessage['parts'][number];

const text = (value: string) => ({ kind: 'text', text: value }) as Part;
const tool = { kind: 'tool_use' } as Part;

const message = (
  turn: number,
  author: 'user' | 'agent',
  parts: Part[],
  stop: FoldedMessage['stop'] = null
): FoldedMessage => ({
  agentSessionId: 'session',
  key: `${turn}:${author}`,
  turn,
  author:
    author === 'user' ? { kind: 'user', userId: null } : { kind: 'agent' },
  requestId: null,
  parts,
  stop,
  pending: false,
  segments: [],
  phase: null,
  postedAt: null,
});

const reply = (
  parts: Part[],
  stop: FoldedMessage['stop'] = { kind: 'end_turn' }
) => [
  message(0, 'user', [text('Do it')], null),
  message(0, 'agent', parts, stop),
];

describe('readNextSteps', () => {
  it.each([
    ['## Next steps'],
    ['**Next steps:**'],
    ['Next steps:'],
    ['### Следующие шаги'],
    ['**Что дальше**'],
  ])('reads the list under %s', (heading) => {
    const { prose, steps } = readNextSteps(
      `Report is ready.\n\n${heading}\n\n1. Check the **totals**\n2. Send to [review](https://example.com)`
    );
    expect(steps).toEqual(['Check the totals', 'Send to review']);
    expect(prose.trim()).toBe('Report is ready.');
  });

  it('keeps a wrapped step whole and leaves out the ticked ones', () => {
    expect(
      readNextSteps(
        '## Next steps\n- [x] Draft\n  with notes\n- [ ] Review\n  the draft\n\nTell me when to start.'
      )
    ).toEqual({ prose: 'Tell me when to start.', steps: ['Review the draft'] });
  });

  it('takes the last such heading, and none from a code block', () => {
    expect(
      readNextSteps(
        '## Next steps\n- Old\n\n## Next steps\n- New\n\n```\n## Next steps\n- Sample\n```'
      ).steps
    ).toEqual(['New']);
  });

  it('finds no steps in a sentence about them', () => {
    expect(
      readNextSteps('The next steps are unclear.\n- One\n- Two').steps
    ).toEqual([]);
    expect(readNextSteps('## Next steps\nNothing is left.').steps).toEqual([]);
  });
});

describe('sessionOutcome', () => {
  it('reports what the agent said after its last tool call', () => {
    expect(
      sessionOutcome(
        reply([
          text('Looking at the files.'),
          tool,
          text('Three files changed.\n\n## Next steps\n- Run the import'),
        ])
      )
    ).toEqual({
      kind: 'finished',
      messageKey: '0:agent',
      summary: 'Three files changed.',
      nextSteps: ['Run the import'],
      tooManySteps: false,
    });
  });

  it('is working until the turn ends, and right after a new prompt', () => {
    expect(sessionOutcome(reply([text('Reading')], null)).kind).toBe('working');
    expect(
      sessionOutcome([
        ...reply([text('Done')]),
        message(1, 'user', [text('Go on')]),
      ]).kind
    ).toBe('working');
    expect(sessionOutcome([]).kind).toBe('none');
  });

  it('ignores a control after the reply', () => {
    expect(
      sessionOutcome([
        ...reply([text('Done')]),
        message(1, 'user', [{ kind: 'control' } as Part]),
      ]).kind
    ).toBe('finished');
  });

  it.each<[string, Part]>([
    [
      'a permission',
      { kind: 'permission', outcome: { kind: 'pending' } } as Part,
    ],
    ['a form', { kind: 'elicitation', outcome: { kind: 'pending' } } as Part],
    ['a held call', { kind: 'tool_approval', status: 'pending' } as Part],
  ])('never offers to answer %s', (_name, part) => {
    const outcome = sessionOutcome(
      reply([text('## Next steps\n- Delete it'), part], null)
    );
    expect(outcome.kind).toBe('asks');
    expect(outcome.nextSteps).toEqual([]);
    expect(canAnswer(outcome)).toBe(false);
  });

  it('offers no steps from a reply that failed or was cut short', () => {
    const steps = text('## Next steps\n- One');
    const failed = sessionOutcome(
      reply([steps], { kind: 'failed', message: 'no' })
    );
    const cut = sessionOutcome(reply([steps], { kind: 'max_tokens' }));
    expect([failed.kind, failed.nextSteps]).toEqual(['failed', []]);
    expect([cut.kind, cut.nextSteps]).toEqual(['stopped', []]);
  });

  it('says when there are more steps than one tap may send', () => {
    const list = Array.from({ length: MAX_NEXT_STEPS + 1 }, (_, i) => `- ${i}`);
    const outcome = sessionOutcome(
      reply([text(`## Next steps\n${list.join('\n')}`)])
    );
    expect(outcome.nextSteps).toHaveLength(MAX_NEXT_STEPS);
    expect(outcome.tooManySteps).toBe(true);
  });
});

it('numbers the steps the way they are shown', () => {
  expect(stepList(['One', 'Two'])).toBe('1. One\n2. Two');
});
