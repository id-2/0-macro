import { draftToCreateBody } from '@app/features/routines/queries/routine-draft';
import { describe, expect, it } from 'vitest';
import { automationDraft } from './automation-draft';
import type { AutomationScenario } from './catalog';
import {
  firstScenarios,
  knownServices,
  type LibraryInput,
  missingNeed,
  scenarioLibrary,
} from './library';

const LETTER_SORTER = 'rox.bots.letter-sorter';
const CHANNEL_ECHO = 'rox.bots.channel-echo';
const DEADLINE_GUARD = 'rox.bots.deadline-guard';

const NOTHING_KNOWN: LibraryInput = {
  services: {},
  addedBots: [],
  botCount: 1,
};

const ids = (input: LibraryInput, kind: string) =>
  scenarioLibrary(input)
    .filter((scenario) => scenario.kind === kind)
    .map(({ id }) => id);

describe('knownServices', () => {
  const inbox = {
    provider: 'GMAIL',
    is_own: true,
    needs_calendar_permission: false,
    has_calendar_data: true,
  };

  it('knows nothing before the lists are read', () => {
    expect(Object.values(knownServices(undefined, undefined))).toEqual([
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
  });

  it('does not take the mailbox by Rox for connected mail', () => {
    const rox = { ...inbox, provider: 'ROX' };

    expect(knownServices([rox], new Set())).toEqual({
      mail: false,
      calendar: false,
      google_drive: false,
      linear: false,
    });
    expect(knownServices([rox, inbox], new Set(['linear']))).toEqual({
      mail: true,
      calendar: true,
      google_drive: false,
      linear: true,
    });
  });

  it('asks for the calendar of an inbox that gave only its mail', () => {
    const mailOnly = {
      ...inbox,
      needs_calendar_permission: true,
      has_calendar_data: false,
    };

    expect(knownServices([mailOnly], undefined)).toMatchObject({
      mail: true,
      calendar: false,
    });
  });
});

describe('scenarioLibrary', () => {
  it('starts with what uses the connected mail', () => {
    const input = {
      ...NOTHING_KNOWN,
      services: { mail: true, calendar: false },
    };

    expect(ids(input, 'request').slice(0, 2)).toEqual([
      'waiting_for_me',
      'month_invoices',
    ]);
    expect(ids(input, 'automation')[0]).toBe('morning_mail');
  });

  it('puts what waits for a connection last, still on offer', () => {
    const input = {
      ...NOTHING_KNOWN,
      services: { mail: false, calendar: true, google_drive: false },
    };

    expect(ids(input, 'request').slice(-3)).toEqual([
      'waiting_for_me',
      'month_invoices',
      'drive_file',
    ]);
  });

  it('brings the topics of the job forward, in either language', () => {
    const titles = ['Senior Software Engineer', 'Разработчик'];

    for (const jobTitle of titles) {
      const first = scenarioLibrary({ ...NOTHING_KNOWN, jobTitle })[0];
      expect(first?.topic).toBe('channels');
    }
  });

  it('does not let the job push forward what cannot start yet', () => {
    const input = {
      ...NOTHING_KNOWN,
      jobTitle: 'Sales manager',
      services: { mail: false, calendar: true },
    };

    expect(ids(input, 'request')[0]).toBe('next_meeting');
    expect(ids(input, 'request').at(-1)).toBe('month_invoices');
  });

  it('asks to connect only what is known to be missing', () => {
    const [mail] = scenarioLibrary(NOTHING_KNOWN);
    if (!mail) throw new Error('the library is empty');

    expect(missingNeed(mail, {})).toBeUndefined();
    expect(missingNeed(mail, { mail: true })).toBeUndefined();
    expect(missingNeed(mail, { mail: false })).toBe('mail');
  });

  it('offers only bots of the catalog that the person does not have', () => {
    const offered = {
      ...NOTHING_KNOWN,
      offeredBots: [LETTER_SORTER, CHANNEL_ECHO],
    };

    expect(ids(NOTHING_KNOWN, 'bot')).toEqual([]);
    expect(ids(offered, 'bot')).toEqual([LETTER_SORTER, CHANNEL_ECHO]);
    expect(ids({ ...offered, addedBots: [LETTER_SORTER] }, 'bot')).toEqual([
      CHANNEL_ECHO,
    ]);
  });

  it('offers no bot to someone with six', () => {
    const offered = { ...NOTHING_KNOWN, offeredBots: [LETTER_SORTER] };

    expect(ids({ ...offered, botCount: 5 }, 'bot')).toEqual([LETTER_SORTER]);
    expect(ids({ ...offered, botCount: 6 }, 'bot')).toEqual([]);
  });
});

describe('firstScenarios', () => {
  const kinds = (input: LibraryInput) =>
    firstScenarios(scenarioLibrary(input)).map(({ kind }) => kind);

  it('shows six, two of each kind', () => {
    const offeredBots = [LETTER_SORTER, CHANNEL_ECHO, DEADLINE_GUARD];

    expect(kinds({ ...NOTHING_KNOWN, offeredBots }).toSorted()).toEqual([
      'automation',
      'automation',
      'bot',
      'bot',
      'request',
      'request',
    ]);
  });

  it('fills the six from the other kinds when there are no bots', () => {
    expect(kinds(NOTHING_KNOWN).toSorted()).toEqual([
      'automation',
      'automation',
      'automation',
      'request',
      'request',
      'request',
    ]);
  });
});

describe('automationDraft', () => {
  const BOT_ID = '0b9f3f0e-8c5e-4a53-9d6b-0b1d5f1c2a3e';
  const texts = { name: 'Name', description: 'About', prompt: 'Do it.' };

  const requestFor = (id: AutomationScenario['id']) => {
    const scenario = scenarioLibrary(NOTHING_KNOWN).find(
      (one): one is AutomationScenario =>
        one.kind === 'automation' && one.id === id
    );
    if (!scenario) throw new Error(`no automation ${id}`);
    return draftToCreateBody(
      automationDraft(scenario, {
        ...texts,
        botId: BOT_ID,
        timeZone: 'Asia/Tokyo',
      })
    );
  };

  it('makes a routine of the bot that is off, in the time zone of its owner', () => {
    expect(requestFor('morning_mail')).toMatchObject({
      name: 'Name',
      description: 'About',
      enabled: false,
      trigger: {
        type: 'cron',
        schedule: '0 30 8 * * 2,3,4,5,6',
        timezone: 'Asia/Tokyo',
      },
      task: { agent: { bot_id: BOT_ID }, user_prompt: 'Do it.' },
    });
  });

  it('waits for the end of a call', () => {
    expect(requestFor('after_call').trigger).toEqual({
      type: 'events',
      filters: [{ events: ['call.ended'] }],
    });
  });

  it('names the app that its runs need', () => {
    expect(requestFor('linear_week').task).toMatchObject({
      mcp_servers: [{ app_slug: 'linear', server_name: 'Linear' }],
    });
  });
});
