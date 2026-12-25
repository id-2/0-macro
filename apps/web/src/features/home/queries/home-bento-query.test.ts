import { NIL_UUID } from '@app/features/next-soup/filters/filter-store';
import { describe, expect, it } from 'vitest';
import { HOME_BENTO_INPUT } from './home-bento-query';

describe('HOME_BENTO_INPUT', () => {
  const filters = HOME_BENTO_INPUT.filters ?? {};

  it('asks for the kinds a feed leaves out by default', () => {
    expect(JSON.stringify(filters.agentSessionFilter)).toContain(
      '"include":true'
    );
    expect(JSON.stringify(filters.databaseFilter)).toContain('"include":true');
    expect(JSON.stringify(filters.crmContactFilter)).toContain(
      '"hidden":false'
    );
    expect(JSON.stringify(filters.calendarEventFilter)).toMatch(/not/i);
  });

  it('leaves the kinds no widget lists out, and only those', () => {
    const matchNothing = Object.entries(filters)
      .filter(([name]) => name !== 'calendarEventFilter')
      .filter(([, filter]) => JSON.stringify(filter)?.includes(NIL_UUID))
      .map(([name]) => name)
      .sort();
    expect(matchNothing).toEqual([
      'channelThreadFilter',
      'foreignEntityFilter',
      'projectFilter',
    ]);
  });

  it('reads one bounded page', () => {
    expect(HOME_BENTO_INPUT.limit).toBe(100);
    expect(HOME_BENTO_INPUT.sortMethod).toBe('UPDATED_AT');
  });
});
