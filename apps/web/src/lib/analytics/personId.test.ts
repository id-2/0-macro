import { describe, expect, it } from 'vitest';
import { hashEmails, hashEmailsDeep } from './personId';

// SHA-256 of `macro|user@example.com`; `person_id/test.rs` checks the same, so
// browser and server events land on one person.
const PERSON =
  '40ee6e4ff273c794401bce3b33dd7ce1e5012d30e4e958c50197b69687feeaad';

describe('hashEmails', () => {
  it.each([
    'macro|user@example.com',
    'macro%7Cuser%40example.com',
    'User@Example.com',
    'user%40example.com',
  ])('gives %s the same person id', (text) => {
    expect(hashEmails(text)).toBe(PERSON);
  });

  it('replaces addresses inside text and keeps the rest', () => {
    expect(hashEmails('/people/user%40example.com?tab=mail')).toBe(
      `/people/${PERSON}?tab=mail`
    );
    expect(hashEmails('pkg@1.2.3 and @team')).toBe('pkg@1.2.3 and @team');
  });

  it('reaches nested properties', () => {
    expect(
      hashEmailsDeep({ a: ['user@example.com', 3, null], b: { c: 'x' } })
    ).toEqual({ a: [PERSON, 3, null], b: { c: 'x' } });
  });
});
