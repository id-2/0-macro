import { describe, expect, it } from 'vitest';
import { type ConnectionSubject, connectionFacts } from './connection-facts';

const textOf = (subject: ConnectionSubject, id: string) =>
  connectionFacts(subject).find((fact) => fact.id === id)?.text;

const CONNECTABLE: ConnectionSubject[] = [
  { kind: 'gmail', own: [], shared: [] },
  { kind: 'outlook', own: [], shared: [] },
  { kind: 'imap', own: [], shared: [] },
  { kind: 'github', username: undefined },
  { kind: 'granola' },
  { kind: 'whatsapp' },
  { kind: 'app', name: 'Trello' },
  { kind: 'server' },
];

describe('connectionFacts', () => {
  it.each(CONNECTABLE)(
    'says whose $kind is, what it may do, its sync, and what disconnecting does',
    (subject) => {
      const ids = connectionFacts(subject).map((fact) => fact.id);
      expect(ids).toEqual(
        expect.arrayContaining(['owner', 'access', 'sync', 'disconnect'])
      );
    }
  );

  it('keeps own inboxes apart from shared ones', () => {
    const none = textOf({ kind: 'gmail', own: [], shared: [] }, 'owner');
    const own = textOf(
      { kind: 'gmail', own: ['a@example.com'], shared: [] },
      'owner'
    );
    const both = textOf(
      { kind: 'gmail', own: ['a@example.com'], shared: ['b@example.com'] },
      'owner'
    );
    expect(own).toContain('a@example.com');
    expect(own).not.toBe(none);
    expect(both).toContain(own);
    expect(both).toContain('b@example.com');
  });

  it('names the app and the linked account', () => {
    for (const fact of ['owner', 'access', 'disconnect'])
      expect(textOf({ kind: 'app', name: 'Trello' }, fact)).toContain('Trello');
    expect(textOf({ kind: 'github', username: 'octocat' }, 'owner')).toContain(
      '@octocat'
    );
  });
});
