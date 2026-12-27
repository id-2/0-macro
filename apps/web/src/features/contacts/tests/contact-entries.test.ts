import { describe, expect, it } from 'vitest';
import {
  buildContactEntries,
  type ContactSources,
  filterContactEntries,
} from '../core/contact-entries';

const ada = 'macro|ada@example.com';
const grace = 'macro|grace@example.com';
const linus = 'macro|linus@example.com';

const entries = (sources: Partial<ContactSources>) =>
  buildContactEntries({
    savedIds: [],
    teammateIds: [],
    people: [],
    ...sources,
  });

describe('buildContactEntries', () => {
  it('lists a saved teammate once, as both', () => {
    const list = entries({ savedIds: [ada], teammateIds: [ada] });
    expect(list).toHaveLength(1);
    expect(list[0]).toMatchObject({ isSaved: true, isTeammate: true });
  });

  it('leaves the viewer out', () => {
    const list = entries({
      savedIds: [ada, grace],
      isViewer: (id) => id === ada,
    });
    expect(list.map((entry) => entry.userId)).toEqual([grace]);
  });

  it('uses the name the viewer gave', () => {
    const [entry] = entries({ savedIds: [ada], names: { [ada]: 'Countess' } });
    expect(entry).toMatchObject({ displayName: 'Countess', isNamed: true });
  });
});

describe('filterContactEntries', () => {
  const list = entries({ savedIds: [ada, linus], teammateIds: [grace] });
  const ids = (query: string, filter: 'all' | 'saved' | 'team') =>
    filterContactEntries(list, query, filter)
      .map((entry) => entry.userId)
      .sort();

  it('shows teammates without a search', () => {
    expect(ids('', 'team')).toEqual([grace]);
    expect(ids('', 'saved')).toEqual([ada, linus]);
    expect(ids('', 'all')).toEqual([ada, grace, linus]);
  });

  it('applies the search inside the filter', () => {
    expect(ids('grace', 'saved')).toEqual([]);
    expect(ids(' GRACE ', 'team')).toEqual([grace]);
  });
});
