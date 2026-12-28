import { describe, expect, it } from 'vitest';
import { byPresence } from './team-online';

describe('byPresence', () => {
  it('lists people online, then the latest seen, then those never seen', () => {
    const order = byPresence([
      { userId: 'never', online: false },
      { userId: 'old', online: false, lastSeenAt: '2026-12-01T00:00:00Z' },
      { userId: 'online', online: true, lastSeenAt: '2026-11-01T00:00:00Z' },
      { userId: 'recent', online: false, lastSeenAt: '2026-12-02T00:00:00Z' },
    ]).map(({ userId }) => userId);
    expect(order).toEqual(['online', 'recent', 'old', 'never']);
  });
});
