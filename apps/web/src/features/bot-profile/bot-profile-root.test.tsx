/**
 * @vitest-environment jsdom
 */

import { BotProposalCard } from '@app/features/agents-view/components/bot-proposal-card';
import type { BotProposal } from '@app/features/agents-view/core/bot-proposal';
import {
  chooseSelectOption,
  selectOptions,
} from '@app/features/settings/tests/select-helpers';
import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { createSignal, Show } from 'solid-js';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest';
import type { ActionRequest } from './core/activity';
import type { Automation, AutomationTrigger } from './schedule/automations';
import { createFakeBrowser, SESSION } from './tests/fake-browser';
import { stubNoAnimations } from './tests/no-animations';
import {
  BOT,
  createFakeService,
  LIMIT,
  renderProfile,
} from './tests/render-profile';

beforeAll(() => {
  setInterfaceLanguage('en');
  // A closing dialog restores the scroll position, which jsdom can't do.
  vi.stubGlobal('scrollTo', () => undefined);
  stubNoAnimations();
});
afterEach(cleanup);
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
  vi.unstubAllGlobals();
});

const HOUR_MS = 3_600_000;

function request(id: string, expiresInMs: number): ActionRequest {
  return {
    id,
    sessionId: `session-${id}`,
    actionType: 'send_email',
    summary: 'Send email to ann@example.com',
    recipients: ['ann@example.com'],
    content: { subject: 'Invoice', body: 'Please pay by Friday.' },
    status: 'pending',
    createdAt: new Date().toISOString(),
    expiresAt: new Date(Date.now() + expiresInMs).toISOString(),
  };
}

const button = (name: string | RegExp) => screen.getByRole('button', { name });

describe('settings', () => {
  it('saves instructions that a reload still shows', async () => {
    const service = createFakeService();
    const first = renderProfile(service, 'settings');
    const form = screen.getByRole('form', { name: 'Instructions' });
    const save = within(form).getByRole<HTMLButtonElement>('button', {
      name: 'Save',
    });
    expect(save.disabled).toBe(true);

    fireEvent.input(screen.getByLabelText('Instructions text'), {
      target: { value: 'Sort my mail and answer nobody.' },
    });
    fireEvent.click(save);
    await waitFor(() => expect(save.disabled).toBe(true));

    first.unmount();
    renderProfile(service, 'settings');
    expect(
      screen.getByLabelText<HTMLTextAreaElement>('Instructions text').value
    ).toBe('Sort my mail and answer nobody.');
  });

  it('keeps what was typed when saving fails', async () => {
    const service = createFakeService();
    renderProfile(service, 'settings');
    fireEvent.input(screen.getByLabelText('Instructions text'), {
      target: { value: 'New text' },
    });
    service.refuseNext(500);
    const form = screen.getByRole('form', { name: 'Instructions' });
    fireEvent.click(within(form).getByRole('button', { name: 'Save' }));

    expect(await within(form).findByRole('alert')).toBeTruthy();
    expect(
      screen.getByLabelText<HTMLTextAreaElement>('Instructions text').value
    ).toBe('New text');
    expect(service.stored().bot?.instructions).toBe('Sort my mail.');
  });

  it('saves the name and a handle the server accepts', async () => {
    const service = createFakeService();
    renderProfile(service, 'settings');
    const form = screen.getByRole('form', { name: 'Name and picture' });
    fireEvent.input(within(form).getByLabelText('Name'), {
      target: { value: 'Почта' },
    });
    fireEvent.input(within(form).getByLabelText('Handle'), {
      target: { value: '@My Mail' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Save' }));

    await waitFor(() =>
      expect(service.stored().bot).toMatchObject({
        name: 'Почта',
        handle: 'my-mail',
      })
    );
  });

  it.each([
    [409, {}, 'Another bot already uses this handle.'],
    [
      400,
      { handleReserved: true },
      'This handle belongs to an agent built into Rox. Choose a different one.',
    ],
    [400, {}, "Couldn't save. Try again."],
  ])('says why a handle was not saved: %i %j', async (status, why, text) => {
    const service = createFakeService();
    renderProfile(service, 'settings');
    const form = screen.getByRole('form', { name: 'Name and picture' });
    fireEvent.input(within(form).getByLabelText('Handle'), {
      target: { value: 'rox' },
    });
    service.refuseNext(status, why);
    fireEvent.click(within(form).getByRole('button', { name: 'Save' }));

    expect((await within(form).findByRole('alert')).textContent).toBe(text);
  });

  it('keeps a mode chosen for a type of action after a reload', async () => {
    const service = createFakeService({
      modes: [
        { actionType: 'read', mode: 'do_it' },
        { actionType: 'send_email', mode: 'ask_first' },
      ],
    });
    const first = renderProfile(service, 'settings');
    const mode = () => button(/^Mode: Send email/);
    expect(selectOptions(mode()).getAllByRole('option')).toHaveLength(4);
    chooseSelectOption(mode(), 'Leave it to me');
    await waitFor(() =>
      expect(service.stored().modes).toEqual([
        { actionType: 'read', mode: 'do_it' },
        { actionType: 'send_email', mode: 'hand_over' },
      ])
    );

    first.unmount();
    renderProfile(service, 'settings');
    expect(mode().textContent).toContain('Leave it to me');
  });

  it('goes back to the saved mode when the change is refused', async () => {
    const service = createFakeService({
      modes: [{ actionType: 'send_email', mode: 'ask_first' }],
    });
    renderProfile(service, 'settings');
    service.refuseNext(403);
    const mode = button(/^Mode: Send email/);
    chooseSelectOption(mode, 'Do it');

    await waitFor(() => expect(mode.textContent).toContain('Ask me first'));
  });

  it.each([
    ['send_email', 'do_if_asked', /only for your own addresses/],
    ['share_access', 'do_if_asked', /only for your own addresses/],
    ['change_settings', 'do_if_asked', /when you ask for it in a conversation/],
    ['start_work', 'do_it', /chat always needs your approval/],
    ['start_work', 'do_if_asked', /chat always needs your approval/],
    ['start_work', 'ask_first', undefined],
    ['edit_workspace', 'do_it', /copying a skill always needs/],
    ['read', 'do_it', /asks before opening a website/],
  ] as const)('says how far %s goes as %s', (actionType, mode, note) => {
    renderProfile(
      createFakeService({ modes: [{ actionType, mode }] }),
      'settings'
    );
    const notes = [
      /only for your own addresses/,
      /when you ask for it in a conversation/,
      /chat always needs your approval/,
      /copying a skill always needs/,
      /asks before opening a website/,
    ];
    expect(notes.filter((one) => screen.queryByText(one)).map(String)).toEqual(
      note ? [String(note)] : []
    );
  });

  it('shows a saved API key that the bot does not use, and removes it', async () => {
    const service = createFakeService({ apiKey: 'Anthropic' });
    renderProfile(service, 'settings');
    expect(screen.getByText('Anthropic API key')).toBeTruthy();

    fireEvent.click(button('Remove key'));
    await waitFor(() => expect(service.stored().apiKey).toBeUndefined());
    expect(screen.queryByText('Saved API key')).toBeNull();
  });

  it('lists what is always handed over without a way to change it', () => {
    renderProfile(createFakeService(), 'settings');
    const heading = screen.getByRole('heading', { name: 'Always left to you' });
    const section = heading.closest('section');
    if (!section) throw new Error('No section around the heading');

    expect(within(section).getByText('Paying')).toBeTruthy();
    expect(within(section).queryAllByRole('button')).toHaveLength(0);
  });

  it('switches one skill off for the bot', async () => {
    const service = createFakeService({
      skills: [
        { id: 'a', name: 'Invoices', builtIn: false, enabled: true },
        { id: 'b', name: 'Travel', builtIn: false, enabled: true },
      ],
    });
    renderProfile(service, 'settings');
    fireEvent.click(screen.getByRole('switch', { name: 'Invoices' }));

    await waitFor(() =>
      expect(service.stored().skills.map((skill) => skill.enabled)).toEqual([
        false,
        true,
      ])
    );
  });

  it('takes back one standing permission', async () => {
    const service = createFakeService({
      grants: [
        {
          id: 'g1',
          actionType: 'send_email',
          recipients: [],
          grantedAt: '2026-12-20T10:00:00Z',
        },
        {
          id: 'g2',
          actionType: 'send_message',
          recipients: ['#sales'],
          automation: { name: 'Digest' },
          grantedAt: '2026-12-20T10:00:00Z',
        },
      ],
    });
    renderProfile(service, 'settings');
    fireEvent.click(button('Revoke: Send email'));

    await waitFor(() =>
      expect(service.stored().grants.map((grant) => grant.id)).toEqual(['g2'])
    );
  });

  it('says what a standing permission covers, by its type', () => {
    const grant = { grantedAt: '2026-12-20T10:00:00Z' };
    const automation = { name: 'Digest' };
    renderProfile(
      createFakeService({
        grants: [
          { ...grant, id: '1', actionType: 'send_email', recipients: [] },
          {
            ...grant,
            id: '2',
            actionType: 'read',
            recipients: [],
            sites: ['news.example.com'],
            automation,
          },
          {
            ...grant,
            id: '3',
            actionType: 'start_work',
            recipients: [],
            automation,
          },
        ],
      }),
      'settings'
    );
    for (const text of [
      'The bot itself, to your own addresses',
      'Automation Digest · Website: news.example.com',
      'Automation Digest',
    ])
      expect(screen.getByText(text)).toBeTruthy();
  });

  it('lets the bot suggest things only once its owner turns that on', async () => {
    const service = createFakeService();
    const first = renderProfile(service, 'settings');
    const suggesting = () =>
      screen.getByRole<HTMLInputElement>('switch', {
        name: 'Look for things to suggest',
      });
    expect(suggesting().checked).toBe(false);

    service.refuseNext(500);
    fireEvent.click(suggesting());
    await waitFor(() => expect(suggesting().disabled).toBe(false));
    expect(suggesting().checked).toBe(false);

    fireEvent.click(suggesting());
    await waitFor(() => expect(service.stored().initiative).toBe(true));

    first.unmount();
    renderProfile(service, 'settings');
    expect(suggesting().checked).toBe(true);
  });

  it('offers no choice of model', () => {
    renderProfile(createFakeService(), 'settings');
    expect(screen.queryByLabelText(/model/i)).toBeNull();
    expect(screen.queryByText(/model/i)).toBeNull();
  });
});

describe('pausing and deleting', () => {
  it('shows the pause on every tab until the bot is resumed', async () => {
    const service = createFakeService();
    renderProfile(service, 'settings');
    fireEvent.click(button('Pause'));
    await screen.findByText('Mail helper is paused');

    fireEvent.click(screen.getByRole('radio', { name: 'Memory' }));
    const notice = screen
      .getByText('Mail helper is paused')
      .closest<HTMLElement>('[role="status"]');
    if (!notice) throw new Error('No pause notice');
    fireEvent.click(within(notice).getByRole('button', { name: 'Resume' }));

    await waitFor(() =>
      expect(screen.queryByText('Mail helper is paused')).toBeNull()
    );
    expect(service.stored().bot?.pausedAt).toBeUndefined();
  });

  it('counts what is deleted with the bot before deleting it', async () => {
    const service = createFakeService({
      automations: 3,
      memory: {
        shared: { revision: 1, entries: [{ line: 1, content: 'Shared' }] },
        own: [
          { id: 'm1', content: 'One', updatedAt: '2026-12-20T10:00:00Z' },
          { id: 'm2', content: 'Two', updatedAt: '2026-12-20T10:00:00Z' },
        ],
      },
    });
    const { deleted } = renderProfile(service, 'settings');
    fireEvent.click(button('Delete'));
    const dialog = await screen.findByRole('dialog');
    const counts = within(dialog)
      .getAllByRole('listitem')
      .map((item) => Number.parseInt(item.textContent ?? '', 10));
    expect(counts).toEqual([3, 0, 2]);
    expect(service.stored().bot).toBeDefined();

    fireEvent.click(
      within(dialog).getByRole('button', { name: 'Delete the bot' })
    );
    await waitFor(() => expect(deleted).toEqual(['Mail helper']));
  });

  it('stays to finish a deletion that left something behind', async () => {
    const service = createFakeService();
    const { deleted } = renderProfile(service, 'settings');
    service.leaveNextDeletionUnfinished();
    fireEvent.click(button('Delete'));
    const dialog = await screen.findByRole('dialog');
    fireEvent.click(
      within(dialog).getByRole('button', { name: 'Delete the bot' })
    );

    const finish = await screen.findByRole('button', {
      name: 'Finish deleting',
    });
    expect(service.stored().bot).toBeUndefined();
    expect(deleted).toEqual([]);

    fireEvent.click(finish);
    await waitFor(() => expect(deleted).toEqual(['Mail helper']));
  });

  it('says so when the bot is not one of the viewer’s', () => {
    renderProfile(createFakeService({ bot: undefined }));
    expect(screen.getByText('This bot is not here')).toBeTruthy();
    expect(screen.queryByRole('radio')).toBeNull();
  });
});

describe('activity', () => {
  it('puts what waits first, with all of its content, and sends the answer', async () => {
    const service = createFakeService({
      requests: [request('r1', 5 * HOUR_MS + 60_000)],
      sessions: [
        {
          id: 'done',
          title: 'Weekly digest',
          state: 'finished',
          scheduled: true,
          updatedAt: '2026-12-21T09:00:00Z',
        },
        {
          id: 'now',
          title: 'Sorting mail',
          state: 'running',
          scheduled: false,
          updatedAt: '2026-12-21T08:00:00Z',
        },
      ],
    });
    renderProfile(service);
    expect(
      screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)
    ).toEqual(['Waiting for you', 'In progress', 'Finished']);

    const card = screen.getByRole('article');
    expect(within(card).getByText('Please pay by Friday.')).toBeTruthy();
    expect(within(card).getByText('Invoice')).toBeTruthy();
    expect(within(card).getByRole('status').textContent).toContain('5 hours');

    fireEvent.click(within(card).getByRole('button', { name: 'Approve' }));
    await waitFor(() => expect(screen.queryByRole('article')).toBeNull());
    expect(service.answers).toEqual([['r1', 'approve']]);
  });

  it('shows an automation’s run that waits for an answer once, by its name', async () => {
    const service = createFakeService({
      requests: [request('a', HOUR_MS)],
      sessions: [
        {
          id: 'session-a',
          title: 'Weekly invoices',
          state: 'finished',
          scheduled: true,
          updatedAt: new Date().toISOString(),
        },
      ],
    });
    const { openedSessions } = renderProfile(service);

    const card = screen.getByRole('article');
    expect(card.textContent).toContain('Weekly invoices');
    expect(screen.queryByRole('button', { name: /^Weekly invoices/ })).toBe(
      null
    );
    fireEvent.click(
      within(card).getByRole('button', { name: 'Open conversation' })
    );
    expect(openedSessions).toEqual(['session-a']);

    fireEvent.click(within(card).getByRole('button', { name: 'Approve' }));
    await waitFor(() => expect(service.answers).toEqual([['a', 'approve']]));
    expect(button(/^Weekly invoices/)).toBeTruthy();
  });

  it('does not let a request be answered after it ran out', () => {
    const service = createFakeService({ requests: [request('r1', -1)] });
    renderProfile(service);
    const card = screen.getByRole('article');
    for (const name of ['Approve', 'Reject'])
      expect(
        within(card).getByRole<HTMLButtonElement>('button', { name }).disabled
      ).toBe(true);
  });

  it('opens a piece of work to its steps', () => {
    const service = createFakeService({
      sessions: [
        {
          id: 'done',
          title: 'Weekly digest',
          state: 'finished',
          scheduled: false,
          updatedAt: '2026-12-21T09:00:00Z',
        },
      ],
      steps: {
        done: [
          { id: '1', label: 'Searched mail', status: 'completed' },
          { id: '2', label: 'Sent a message', status: 'failed' },
        ],
      },
    });
    const { openedSessions } = renderProfile(service);
    const row = button(/Weekly digest/);
    expect(screen.queryByText('Searched mail')).toBeNull();

    fireEvent.click(row);
    expect(row.getAttribute('aria-expanded')).toBe('true');
    const steps = screen.getByRole('region', { name: 'Steps' });
    expect(within(steps).getAllByRole('listitem')).toHaveLength(2);

    fireEvent.click(button('Open conversation'));
    expect(openedSessions).toEqual(['done']);
  });

  it('offers another try when the work could not be read', async () => {
    const service = createFakeService();
    service.setDown(true);
    renderProfile(service);
    expect(screen.queryByText('Nothing yet')).toBeNull();

    fireEvent.click(screen.getAllByRole('button', { name: 'Retry' })[0]);
    expect(await screen.findByText('Nothing yet')).toBeTruthy();
  });
});

describe('memory', () => {
  const memory = {
    shared: {
      revision: 4,
      entries: [
        { line: 1, content: 'Lives in Tbilisi' },
        { line: 2, content: 'Prefers short answers' },
      ],
    },
    own: [
      {
        id: 'm1',
        content: 'Invoices come on Mondays',
        updatedAt: '2026-12-20T10:00:00Z',
        sourceSessionId: 'session-7',
      },
      {
        id: 'm2',
        content: 'Ann is the accountant',
        updatedAt: '2026-12-20T10:00:00Z',
      },
    ],
  };

  it('shows both memories, each entry with where it came from', () => {
    const { openedSessions } = renderProfile(
      createFakeService({ memory }),
      'memory'
    );
    const entry = (text: string) => {
      const row = screen.getByText(text).closest('li');
      if (!row) throw new Error(`No entry for ${text}`);
      return within(row);
    };
    expect(entry('Lives in Tbilisi').getByText('Shared memory')).toBeTruthy();
    expect(
      entry('Ann is the accountant').getByText('Saved by the bot')
    ).toBeTruthy();

    fireEvent.click(
      entry('Invoices come on Mondays').getByRole('button', {
        name: 'From a conversation',
      })
    );
    expect(openedSessions).toEqual(['session-7']);
  });

  it('edits one entry of the bot and leaves the rest', async () => {
    const service = createFakeService({ memory });
    renderProfile(service, 'memory');
    fireEvent.click(button('Edit: Invoices come on Mondays'));
    fireEvent.input(screen.getByLabelText('Memory text'), {
      target: { value: 'Invoices come\non Fridays' },
    });
    fireEvent.click(button('Save'));

    expect(await screen.findByText('Invoices come on Fridays')).toBeTruthy();
    expect(service.stored().memory.shared).toEqual(memory.shared);
    expect(service.stored().memory.own[1]).toEqual(memory.own[1]);
  });

  it('deletes one shared line', async () => {
    const service = createFakeService({ memory });
    renderProfile(service, 'memory');
    fireEvent.click(button('Delete: Lives in Tbilisi'));
    const dialog = await screen.findByRole('dialog');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Delete' }));

    await waitFor(() =>
      expect(service.stored().memory.shared.entries).toEqual([
        { line: 1, content: 'Prefers short answers' },
      ])
    );
    expect(service.stored().memory.own).toEqual(memory.own);
  });

  it('never writes over a shared line that changed while it was edited', async () => {
    const service = createFakeService({ memory });
    renderProfile(service, 'memory');
    fireEvent.click(button('Edit: Prefers short answers'));
    fireEvent.input(screen.getByLabelText('Memory text'), {
      target: { value: 'Prefers long answers' },
    });
    const changed = {
      revision: 5,
      entries: [
        { line: 1, content: 'Lives in Tbilisi' },
        { line: 2, content: 'Allergic to nuts' },
      ],
    };
    service.update({ memory: { ...memory, shared: changed } });
    fireEvent.click(button('Save'));

    expect(await screen.findByRole('alert')).toBeTruthy();
    expect(service.stored().memory.shared).toEqual(changed);
    expect(
      screen.getByLabelText<HTMLTextAreaElement>('Memory text').value
    ).toBe('Prefers long answers');
  });
});

describe('connections', () => {
  it('does not limit the bot to no apps at all', async () => {
    const service = createFakeService();
    renderProfile(service, 'connections');
    const form = screen.getByRole('form', { name: 'Apps' });
    fireEvent.click(
      within(form).getByRole('radio', { name: 'Only the apps I choose' })
    );
    const save = within(form).getByRole<HTMLButtonElement>('button', {
      name: 'Save',
    });
    expect(save.disabled).toBe(true);

    fireEvent.click(button('Pick Linear'));
    fireEvent.click(save);
    await waitFor(() =>
      expect(service.stored().bot?.apps).toEqual({
        scope: 'selected',
        servers: [{ app_slug: 'linear', server_name: 'Linear' }],
      })
    );
  });

  const browsing = () => createFakeBrowser({ available: true, session: null });
  const LOGIN = {
    savedAt: '2026-12-01T00:00:00Z',
    expiresAt: '2999-01-15T12:00:00Z',
  };

  it('can recheck an unavailable browser without exposing sites or opening a session', () => {
    const browser = createFakeBrowser({ available: false, session: null });
    const service = createFakeService({ sites: [{ site: 'a.com' }] }, browser);
    renderProfile(service, 'connections');
    expect(screen.queryByText('Sites and logins')).toBeNull();
    expect(screen.queryByText('a.com')).toBeNull();
    browser.setStatus('failed');
    fireEvent.click(button('Check again'));
    expect(screen.queryByRole('form', { name: 'Add site' })).toBeNull();
    browser.setBrowser({ available: true, session: null });
    expect(screen.getByRole('form', { name: 'Add site' })).toBeTruthy();
    expect(browser.screens).toEqual([]);
    expect(browser.sent).toEqual([]);
  });

  it('adds a site from a pasted address, and says why one was not added', async () => {
    const service = createFakeService({}, browsing());
    renderProfile(service, 'connections');
    expect(screen.getByText('No sites yet.')).toBeTruthy();
    const form = screen.getByRole('form', { name: 'Add site' });
    const field = within(form).getByLabelText<HTMLInputElement>('Website');
    const add = (value: string) => {
      fireEvent.input(field, { target: { value } });
      fireEvent.submit(form);
    };

    add('my shop');
    expect(within(form).getByRole('alert').textContent).toContain(
      'such as example.com'
    );
    service.refuseNext(400);
    add('rox.one');
    await waitFor(() =>
      expect(within(form).getByRole('alert').textContent).toContain(
        "This site can't be added."
      )
    );
    expect(field.value).toBe('rox.one');

    add('https://Shop.example.com/cart');
    expect(await screen.findByText('shop.example.com')).toBeTruthy();
    expect(service.stored().sites).toEqual([{ site: 'shop.example.com' }]);
    await waitFor(() => expect(field.value).toBe(''));
  });

  it('shows until when each login lasts, revokes it and removes a site', async () => {
    const service = createFakeService(
      {
        sites: [
          { site: 'a.com', login: LOGIN },
          {
            site: 'b.com',
            login: { ...LOGIN, expiresAt: '2020-01-15T12:00:00Z' },
          },
          { site: 'c.com' },
        ],
      },
      browsing()
    );
    renderProfile(service, 'connections');
    expect(screen.getByText(/^Signed in until .*2999/)).toBeTruthy();
    expect(screen.getByText(/^Login expired on .*2020/)).toBeTruthy();
    expect(screen.getByText('Not signed in')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Sign out of c.com' })).toBe(
      null
    );

    fireEvent.click(button('Sign out of a.com'));
    let dialog = await screen.findByRole('dialog');
    service.refuseNext(500);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Sign out' }));
    expect(await within(dialog).findByRole('alert')).toBeTruthy();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Sign out' }));
    await waitFor(() =>
      expect(service.stored().sites[0]).toEqual({ site: 'a.com' })
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

    fireEvent.click(button('Remove b.com'));
    dialog = await screen.findByRole('dialog');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Remove' }));
    await waitFor(() =>
      expect(service.stored().sites.map(({ site }) => site)).toEqual([
        'a.com',
        'c.com',
      ])
    );
  });

  it('leads to an open browser from every tab', () => {
    const browser = createFakeBrowser({ available: true, session: SESSION });
    renderProfile(createFakeService({}, browser), 'memory');
    expect(button('Open browser')).toBeTruthy();
    browser.setSession(null);
    expect(screen.queryByRole('button', { name: 'Open browser' })).toBeNull();
  });
});

function automation(
  id: string,
  trigger: AutomationTrigger,
  rest: Partial<Automation> = {}
): Automation {
  return {
    id,
    name: id,
    createdAt: '2026-12-01T00:00:00Z',
    enabled: true,
    finished: false,
    priority: 'normal',
    blockReasons: [],
    triggers: [trigger],
    ...rest,
  };
}

const daily = (hour: number): AutomationTrigger => ({
  kind: 'schedule',
  cron: `0 0 ${hour} * * *`,
  timeZone: 'UTC',
});
const onMail: AutomationTrigger = {
  kind: 'event',
  events: ['email.message_received'],
};

describe('schedule', () => {
  beforeEach(() => {
    vi.useFakeTimers({
      toFake: ['Date'],
      now: new Date('2026-12-21T12:00:00Z'),
    });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  const lane = (name: string) => within(screen.getByRole('region', { name }));
  const names = (name: string) =>
    ['Digest', 'Report', 'Invoices'].filter((one) =>
      lane(name).queryByText(one)
    );
  const schedule = {
    own: [
      automation('Digest', daily(9)),
      automation('Report', { kind: 'once', at: '2026-12-21T15:00:00Z' }),
      automation('Invoices', onMail),
    ],
    others: [],
  };

  it('puts each kind of automation into its lane, by day and by week', () => {
    renderProfile(createFakeService({ schedule }), 'schedule');
    const check = () => {
      expect(names('On schedule')).toEqual(['Digest']);
      expect(names('One-off')).toEqual(['Report']);
      expect(names('On event')).toEqual(['Invoices']);
    };
    check();
    fireEvent.click(screen.getByRole('radio', { name: 'Week' }));
    check();
  });

  it('shows every reason that holds an automation and resumes the bot', async () => {
    const service = createFakeService({
      bot: { ...BOT, pausedAt: '2026-12-21T10:00:00Z' },
      schedule: {
        own: [
          automation('Digest', daily(9), {
            blockReasons: ['bot_paused', 'daily_limit'],
          }),
        ],
        others: [],
      },
    });
    const { tab } = renderProfile(service, 'schedule');
    const held = screen.getByRole('region', { name: 'On hold: Digest' });
    expect(within(held).getAllByRole('listitem')).toHaveLength(2);

    fireEvent.click(
      within(held).getByRole('button', { name: 'Resume the bot' })
    );
    await waitFor(() => expect(service.stored().bot?.pausedAt).toBeUndefined());
    fireEvent.click(
      within(held).getByRole('button', { name: 'See the limit' })
    );
    expect(tab()).toBe('spend');
  });

  it('keeps a finished one-off on its day, outside the active ones', () => {
    const service = createFakeService({
      schedule: {
        own: [
          automation('Digest', daily(9)),
          automation(
            'Report',
            { kind: 'once', at: '2026-12-20T15:00:00Z' },
            { finished: true }
          ),
        ],
        others: [],
      },
    });
    renderProfile(service, 'schedule');
    expect(names('One-off')).toEqual([]);
    expect(screen.getByText('1 active automation')).toBeTruthy();

    fireEvent.click(button('Previous day'));
    expect(names('One-off')).toEqual(['Report']);
    expect(screen.getByText('1 active automation')).toBeTruthy();
  });

  it('counts what events did in the last 24 hours, with the dropped ones', () => {
    const ago = (hours: number) => Date.now() - hours * HOUR_MS;
    renderProfile(
      createFakeService({
        schedule,
        runs: {
          costs: {},
          firings: {
            Invoices: [
              { at: ago(1), skipped: false },
              { at: ago(20), skipped: false },
              { at: ago(2), skipped: true },
              { at: ago(30), skipped: false },
            ],
          },
        },
      }),
      'schedule'
    );
    const events = lane('On event');
    expect(events.getByText(/2 runs/).textContent).toContain('1 event dropped');
  });

  it('adds up what the automations that are on will likely cost', () => {
    const cost = (dollars: number) => ({
      samples: 5,
      medianMicros: dollars * 1_000_000,
      lowestMicros: 0,
      highestMicros: dollars * 1_000_000,
    });
    renderProfile(
      createFakeService({
        schedule: {
          own: [
            automation('Digest', daily(9)),
            automation('Report', daily(10)),
            automation('Invoices', daily(11), { enabled: false }),
          ],
          others: [],
        },
        runs: {
          costs: { Digest: cost(1), Report: cost(2), Invoices: cost(4) },
          firings: {},
        },
      }),
      'schedule'
    );
    const total = screen.getByRole('region', { name: 'Likely spend' });
    const amounts = within(total)
      .getAllByRole('definition')
      .map((amount) => amount.textContent);
    expect(amounts).toEqual(['≈ $3.00', '≈ $90.00']);
    expect(within(total).queryByText('Estimate')).toBeNull();
  });

  it('warns when another bot waits for the same event', () => {
    const others = [
      {
        id: 'leads',
        name: 'Leads',
        botName: 'Sales helper',
        enabled: true,
        triggers: [onMail],
      },
    ];
    renderProfile(
      createFakeService({ schedule: { ...schedule, others } }),
      'schedule'
    );
    expect(screen.getByRole('note').textContent).toContain('Sales helper');
  });
});

describe('spend', () => {
  const DOLLAR = 1_000_000;
  const totals = (dollars: number) => ({
    calls: 12,
    costMicros: dollars * DOLLAR,
    inputTokens: 34_000,
    outputTokens: 560,
    cacheReadTokens: 78,
    cacheWriteTokens: 90,
  });
  const reports = {
    1: {
      days: [
        { day: '2026-12-21', background: totals(3), conversation: totals(0) },
      ],
      automations: [{ automationId: 'Digest', runs: 2, spend: totals(3) }],
    },
  };
  const schedule = { own: [automation('Digest', daily(9))], others: [] };

  it('opens what an automation spent to its calls and tokens', () => {
    renderProfile(createFakeService({ schedule, reports }), 'spend');
    const row = button(/Digest/);
    expect(row.textContent).toContain('$3.00');
    expect(row.textContent).toContain('2 runs');
    expect(screen.queryByText('34,000')).toBeNull();

    fireEvent.click(row);
    expect(screen.getByText('34,000')).toBeTruthy();
    expect(screen.getByText('AI calls').nextElementSibling?.textContent).toBe(
      '12'
    );
  });

  it('keeps the caps after a reload, and takes one away again', async () => {
    const service = createFakeService();
    const first = renderProfile(service, 'spend');
    const cap = () => screen.getByLabelText<HTMLInputElement>('A day, $');
    const save = () =>
      within(screen.getByRole('form', { name: 'Caps' })).getByRole('button', {
        name: 'Save',
      });
    fireEvent.input(cap(), { target: { value: '7,5' } });
    fireEvent.click(save());
    await waitFor(() =>
      expect(service.stored().limit.bot.caps.dailyMicros).toBe(7.5 * DOLLAR)
    );

    first.unmount();
    renderProfile(service, 'spend');
    expect(cap().value).toBe('7.5');
    fireEvent.input(cap(), { target: { value: '' } });
    fireEvent.click(save());
    await waitFor(() =>
      expect(service.stored().limit.bot.caps.dailyMicros).toBeUndefined()
    );
  });

  it('does not save a cap that is no amount', () => {
    renderProfile(createFakeService(), 'spend');
    const form = within(screen.getByRole('form', { name: 'Caps' }));
    fireEvent.input(form.getByLabelText('One run, $'), {
      target: { value: 'lots' },
    });
    expect(form.getByRole('alert')).toBeTruthy();
    expect(
      form.getByRole<HTMLButtonElement>('button', { name: 'Save' }).disabled
    ).toBe(true);
  });

  it('names what stopped once the limit is used up', () => {
    const service = createFakeService({
      limit: {
        ...LIMIT,
        spentMicros: LIMIT.limitMicros,
        remainingMicros: 0,
        level: 'spent',
      },
      schedule: {
        own: [
          automation('Digest', daily(9), { blockReasons: ['daily_limit'] }),
          automation('Report', daily(9), { blockReasons: ['failures'] }),
          automation('Invoices', daily(9), {
            enabled: false,
            blockReasons: ['daily_limit'],
          }),
        ],
        others: [],
      },
    });
    renderProfile(service, 'spend');
    const notice = screen
      .getByText('The daily limit is used up')
      .closest<HTMLElement>('[role="status"]');
    if (!notice) throw new Error('No notice around the title');
    const stopped = within(notice).getAllByRole('listitem');
    expect(stopped.map((item) => item.textContent)).toEqual(['Digest']);
  });

  it('changes which automation stops first', async () => {
    const service = createFakeService({ schedule, reports });
    renderProfile(service, 'spend');
    fireEvent.click(button(/Digest/));
    chooseSelectOption(button(/^Priority: Digest/), 'Important');
    await waitFor(() =>
      expect(service.stored().schedule.own[0]?.priority).toBe('important')
    );
  });
});

describe('a proposed change', () => {
  it('shows the old text beside the new one and applies the new one', () => {
    const proposal: BotProposal = {
      id: 'p1',
      bot_id: BOT.id,
      change: { kind: 'edit_bot', instructions: 'Sort mail and tasks.' },
      previous: { instructions: BOT.instructions },
    };
    const [instructions, setInstructions] = createSignal(BOT.instructions);
    const [waiting, setWaiting] = createSignal(true);
    render(() => (
      <>
        <output>{instructions()}</output>
        <Show when={waiting()}>
          <BotProposalCard
            proposal={proposal}
            answering={false}
            onApply={() => {
              if (proposal.change.kind !== 'edit_bot') return;
              setInstructions(proposal.change.instructions ?? '');
              setWaiting(false);
            }}
            onReject={() => setWaiting(false)}
          />
        </Show>
      </>
    ));
    const card = within(
      screen.getByRole('region', { name: 'Change this bot' })
    );
    expect(card.getByText('Sort my mail.')).toBeTruthy();
    expect(card.getByText('Sort mail and tasks.')).toBeTruthy();
    expect(screen.getByRole('status').textContent).toBe('Sort my mail.');

    fireEvent.click(card.getByRole('button', { name: 'Apply' }));
    expect(screen.getByRole('status').textContent).toBe('Sort mail and tasks.');
  });
});
