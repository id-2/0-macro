import type { DocumentPeer } from '@core/component/LexicalMarkdown/collaboration/workspace-presence';
import { describe, expect, it } from 'vitest';
import { documentParticipantsOf } from './document-participants';

const peer = (
  userId: string | undefined,
  activity?: DocumentPeer['activity']
): DocumentPeer => ({
  user: { userId, color: 'red' },
  selection: null,
  activity,
});

const shown = (peers: DocumentPeer[]) =>
  documentParticipantsOf(peers).map(({ userId, agent, activity }) => ({
    userId,
    agent,
    activity,
  }));

describe('documentParticipantsOf', () => {
  it('lists a reader, an editor and a working agent with their activities', () => {
    expect(
      shown([
        peer('Planner (AI)', 'editing'),
        peer('macro|alice@example.com', 'reading'),
        peer('macro|bob@example.com', 'editing'),
      ])
    ).toEqual([
      { userId: 'macro|alice@example.com', agent: false, activity: 'reading' },
      { userId: 'macro|bob@example.com', agent: false, activity: 'editing' },
      { userId: 'Planner (AI)', agent: true, activity: 'editing' },
    ]);
  });

  it('shows a commenter and an agent waiting between edits', () => {
    expect(
      shown([peer('carol', 'commenting'), peer('Planner (AI)', 'thinking')])
    ).toEqual([
      { userId: 'carol', agent: false, activity: 'commenting' },
      { userId: 'Planner (AI)', agent: true, activity: 'thinking' },
    ]);
  });

  it('falls back for peers without an activity or with one that does not fit', () => {
    expect(
      shown([
        peer('older-client'),
        peer('person', 'thinking'),
        peer('ai|alice'),
        peer('Writer (AI)', 'reading'),
      ])
    ).toEqual([
      { userId: 'older-client', agent: false, activity: 'reading' },
      { userId: 'person', agent: false, activity: 'reading' },
      { userId: 'ai|alice', agent: true, activity: 'editing' },
      { userId: 'Writer (AI)', agent: true, activity: 'editing' },
    ]);
  });

  it('shows a user open in several tabs once, with the busiest activity', () => {
    expect(
      shown([
        peer('alice', 'reading'),
        peer('alice', 'editing'),
        peer('alice', 'commenting'),
        peer(undefined, 'editing'),
      ])
    ).toEqual([{ userId: 'alice', agent: false, activity: 'editing' }]);
  });
});
