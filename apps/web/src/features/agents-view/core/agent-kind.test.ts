import { describe, expect, it } from 'vitest';
import { composerModeForAgent, isPersonalBotSession } from './agent-kind';

it.each([
  ['a person’s agent on Rox’s own runtime', 'macro-inmem', true, true],
  ['the same by the slug agents store', 'in-memory', true, true],
  ['a person’s agent on another runtime', 'macrod', true, false],
  ['a person’s agent on a paired computer', 'roxd', true, false],
  ['a team’s agent', 'macro-inmem', false, false],
  ['one whose owner is not known yet', 'macro-inmem', undefined, false],
])(
  'tells a personal bot by its owner and runtime: %s',
  (_, harness, ownedByUser, personal) => {
    expect(isPersonalBotSession({ harness }, { ownedByUser })).toBe(personal);
  }
);

describe('composerModeForAgent', () => {
  it('keeps Auto for a chat agent', () => {
    expect(composerModeForAgent('auto', 'agent')).toBe('auto');
  });

  it('switches Auto and Chat to Code for a coding agent', () => {
    expect(composerModeForAgent('auto', 'coder')).toBe('code');
    expect(composerModeForAgent('chat', 'coder')).toBe('code');
  });

  it('switches Code to Chat for a chat agent', () => {
    expect(composerModeForAgent('code', 'agent')).toBe('chat');
  });

  it('keeps a mode that already shows the agent', () => {
    expect(composerModeForAgent('chat', 'agent')).toBe('chat');
    expect(composerModeForAgent('code', 'coder')).toBe('code');
  });
});
