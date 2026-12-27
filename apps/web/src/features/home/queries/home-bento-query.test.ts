import { NIL_UUID } from '@app/features/next-soup/filters/filter-store';
import { describe, expect, it } from 'vitest';
import { HOME_BENTO_INPUT } from './home-bento-query';
import {
  HOME_AGENTS_MAIL_INPUT,
  HOME_CHATS_INPUT,
  HOME_CRM_INPUT,
  HOME_DATABASES_INPUT,
  HOME_FILES_INPUT,
  HOME_MEETINGS_INPUT,
  HOME_SESSIONS_INPUT,
} from './home-widget-inputs';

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

/** The kinds a widget's request does not rule out, of those a feed lists. */
const requestedKinds = (input: typeof HOME_BENTO_INPUT) =>
  [
    'documentFilter',
    'emailFilter',
    'channelFilter',
    'chatFilter',
    'callFilter',
    'crmCompanyFilter',
    'projectFilter',
  ].filter(
    (name) =>
      !JSON.stringify(
        Object.entries(input.filters ?? {}).find(([key]) => key === name)?.[1]
      )?.includes(NIL_UUID)
  );

describe('widget requests', () => {
  it('ask only for the kinds their widget lists', () => {
    expect(requestedKinds(HOME_SESSIONS_INPUT)).toEqual(['chatFilter']);
    expect(requestedKinds(HOME_FILES_INPUT)).toEqual(['documentFilter']);
    expect(requestedKinds(HOME_CHATS_INPUT)).toEqual(['channelFilter']);
    expect(requestedKinds(HOME_AGENTS_MAIL_INPUT)).toEqual(['emailFilter']);
    expect(requestedKinds(HOME_CRM_INPUT)).toEqual(['crmCompanyFilter']);
    expect(requestedKinds(HOME_MEETINGS_INPUT)).toEqual(['callFilter']);
    expect(requestedKinds(HOME_DATABASES_INPUT)).toEqual([]);
  });
});
