import { expect, it } from 'vitest';
import { isPersonalBotSession } from './agent-kind';

it.each([
  ['a person’s agent on Rox’s own runtime', 'macro-inmem', true, true],
  ['the same by the slug agents store', 'in-memory', true, true],
  ['a person’s agent on another runtime', 'macrod', true, false],
  ['a team’s agent', 'macro-inmem', false, false],
  ['one whose owner is not known yet', 'macro-inmem', undefined, false],
])(
  'tells a personal bot by its owner and runtime: %s',
  (_, harness, ownedByUser, personal) => {
    expect(isPersonalBotSession({ harness }, { ownedByUser })).toBe(personal);
  }
);
