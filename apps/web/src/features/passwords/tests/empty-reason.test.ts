import { describe, expect, it } from 'vitest';
import { draftAccessScope, itemAccessScope } from '../core/access-scope';
import { vaultEmptyReason } from '../core/empty-reason';

const list = { search: '', filter: 'all', kindCount: 0, itemCount: 3 } as const;

describe('vaultEmptyReason', () => {
  it('calls the vault empty only when it holds no items', () => {
    expect(vaultEmptyReason({ ...list, itemCount: 0 })).toBe('vault');
    expect(vaultEmptyReason({ ...list, itemCount: 0, kindCount: 1 })).toBe(
      'vault'
    );
    expect(vaultEmptyReason({ ...list, kindCount: 1 })).toBe('kinds');
  });

  it('names the collection that has nothing in it', () => {
    expect(vaultEmptyReason({ ...list, filter: 'shared' })).toBe('shared');
    expect(vaultEmptyReason({ ...list, filter: 'folder:one' })).toBe('folder');
  });

  it('puts what the viewer typed or picked before the collection', () => {
    const narrowed = { ...list, filter: 'shared', kindCount: 2 } as const;
    expect(vaultEmptyReason(narrowed)).toBe('kinds');
    expect(vaultEmptyReason({ ...narrowed, search: 'bank' })).toBe('search');
    expect(vaultEmptyReason({ ...list, search: '  ', filter: 'recent' })).toBe(
      'recent'
    );
  });
});

describe('access scope', () => {
  it('never calls an item shared with people private', () => {
    expect(itemAccessScope({ shared: true, sharedWithTeam: false })).toBe(
      'recipients'
    );
    expect(itemAccessScope({ shared: true, sharedWithTeam: true })).toBe(
      'team'
    );
    expect(itemAccessScope({ shared: false, sharedWithTeam: false })).toBe(
      'private'
    );
  });

  it('never promises team access in a personal vault', () => {
    expect(draftAccessScope({ private: false }, false)).toBe('team');
    expect(draftAccessScope({ private: false }, true)).toBe('private');
    expect(draftAccessScope({ private: true }, false)).toBe('private');
  });
});
