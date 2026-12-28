import { interfaceLanguageReady, setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OwnBot, TemplateBot } from '../core/bots';
import {
  createFakeBots,
  DEADLINE_ID,
  DEALS_ID,
  INBOX,
  INBOX_ID,
} from '../tests/fake-bots';
import { createFakeExtensionsService } from '../tests/fake-source';
import { renderSurface } from '../tests/render-surface';

const device = vi.hoisted(() => ({ touch: false }));
vi.mock('@core/mobile/isTouchDevice', () => ({
  isTouchDevice: () => device.touch,
}));
// No Posthog provider in tests: flagged surfaces stay off.
vi.mock('@app/lib/analytics/posthog', () => ({
  useFeatureFlag: () => () => false,
}));
vi.mock('@queries/extensions/effective-set', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useExtensionEffectiveSetQuery: () => ({ data: undefined }),
}));

beforeEach(() => {
  device.touch = false;
  setInterfaceLanguage('en');
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    }
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function open(
  fake: ReturnType<typeof createFakeBots>,
  options: Parameters<typeof renderSurface>[1] = {}
) {
  return renderSurface(createFakeExtensionsService(), {
    tab: 'bots',
    packageLanguage: 'en',
    fakeBots: fake,
    ...options,
  });
}

const ownBots = (count: number): OwnBot[] =>
  Array.from({ length: count }, (_, index) => ({
    id: `own-${index}`,
    name: `Bot ${index}`,
    handle: `bot-${index}`,
  }));

const button = (name: string | RegExp) => screen.findByRole('button', { name });

describe('the Bots tab', () => {
  it('shows templates in the interface language, by category', async () => {
    setInterfaceLanguage('ru');
    await interfaceLanguageReady(5_000);
    open(createFakeBots(), { packageLanguage: 'ru' });

    const shelf = screen.getByRole('region', { name: 'Почта и сообщения' });
    expect(within(shelf).getByText('Разборщик писем')).toBeTruthy();
    expect(within(shelf).getByText('Раскладывает новую почту.')).toBeTruthy();
    expect(within(shelf).queryByText('Радар сделок')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Продажи и клиенты' }));
    const tiles = screen.getAllByTestId('bot-template');
    expect(tiles.map((tile) => tile.dataset.package)).toEqual([DEALS_ID]);
  });

  it('finds a template by a word of its description', () => {
    open(createFakeBots(), { search: { q: 'quiet' } });
    const tiles = screen.getAllByTestId('bot-template');
    expect(tiles.map((tile) => tile.dataset.package)).toEqual([DEALS_ID]);
  });

  it('keeps a withdrawn bot, marked, and says its template is gone', async () => {
    const fake = createFakeBots({
      own: [{ id: 'b1', name: 'My mail', handle: 'mail' }],
      installed: [
        { botId: 'b1', templateId: 'rox.bots.gone', withdrawn: true },
      ],
    });
    const view = open(fake);
    const row = screen.getByTestId('catalog-bot');
    expect(within(row).getByText('My mail')).toBeTruthy();
    expect(row.textContent).toContain('No longer in the catalog');
    fireEvent.click(within(row).getByRole('button', { name: /Open the pro/ }));
    expect(view.openedBots).toEqual([['b1', undefined]]);

    cleanup();
    open(createFakeBots(), { packageId: 'rox.bots.gone' });
    expect(
      await screen.findByText('This bot is no longer in the catalog')
    ).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Add bot' })).toBeNull();
  });
});

describe('adding a bot', () => {
  it('lists connections and automations, connects in place, then opens the new bot with its final tag', async () => {
    const fake = createFakeBots({
      own: [{ id: 'own-1', name: 'Mail', handle: 'inbox' }],
    });
    const view = open(fake);
    fireEvent.click(screen.getByRole('button', { name: 'Add Deal Radar' }));

    const connect = await button('Connect HubSpot');
    expect(screen.getByTestId('bot-automation').textContent).toBe(
      'Weekday morning summaryNeeds HubSpot'
    );
    expect(screen.getByText(/All of this is off/)).toBeTruthy();
    expect(fake.calls.plan[0]).toEqual({
      kind: 'install',
      packageId: DEALS_ID,
      bot: { locale: 'en', timezone: 'Europe/Moscow' },
    });

    fireEvent.click(connect);
    await screen.findByText('Connected');
    expect(fake.calls.connect).toEqual(['hubspot']);
    expect(screen.queryByText(/Needs HubSpot/)).toBeNull();
    // Nothing is made before the person confirms.
    expect(fake.calls.apply).toEqual([]);

    fireEvent.click(await button('Add bot'));
    await waitFor(() => expect(view.openedChats).toEqual(['bot-2']));
    expect(view.announced).toEqual([['Deal Radar', 'inbox-2']]);
    // The consent is for the plan made after the connection.
    expect(fake.calls.consent).toEqual(['sha256:bot-plan-2']);
  });

  it('does not promise help on the due day while that event is off', async () => {
    const fake = createFakeBots();
    fake.setTemplates([{ ...INBOX, id: DEADLINE_ID }]);
    fake.setTaskDates(false);
    open(fake, { packageId: DEADLINE_ID });

    const automation = await screen.findByTestId('bot-automation');
    expect(automation.textContent).toContain('Not available to you yet');

    fake.setTaskDates(true);
    expect(automation.textContent).toBe('Weekday morning summary');
  });

  it('goes on without a connection that failed', async () => {
    const fake = createFakeBots();
    fake.next.connect = 'failed';
    const view = open(fake, { packageId: DEALS_ID });
    fireEvent.click(await button('Connect HubSpot'));
    await screen.findByText(/Couldn’t connect HubSpot/);
    fireEvent.click(await button('Add bot'));
    await waitFor(() => expect(view.openedChats).toHaveLength(1));
  });

  it('opens the chat of the bot the person has instead of adding another', async () => {
    const fake = createFakeBots({
      own: ownBots(6),
      installed: [{ botId: 'own-1', templateId: INBOX_ID, withdrawn: false }],
    });
    const view = open(fake, { packageId: INBOX_ID });

    fireEvent.click(await button('Open the chat with Bot 1'));

    expect(view.openedChats).toEqual(['own-1']);
    expect(screen.queryByRole('button', { name: 'Add bot' })).toBeNull();
    expect(fake.calls.apply).toEqual([]);
  });

  it('allows a fresh install after deletion while the previous origin is cached', async () => {
    const fake = createFakeBots({
      own: ownBots(1),
      installed: [{ botId: 'own-0', templateId: INBOX_ID, withdrawn: false }],
    });
    const view = open(fake, { packageId: INBOX_ID });
    await button('Open the chat with Bot 0');
    fake.setOwn([]);
    fireEvent.click(await button('Add bot'));
    await waitFor(() => expect(view.openedChats).toEqual(['bot-1']));
    expect(fake.calls.apply).toHaveLength(1);
  });

  it('does not navigate on a late identity read after signing in again', async () => {
    const fake = createFakeBots();
    let finish!: () => void;
    const waiting = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const read = vi.spyOn(fake.bots, 'read').mockImplementation(async () => {
      await waiting;
      return undefined;
    });
    const view = open(fake, { packageId: INBOX_ID });
    fireEvent.click(await button('Add bot'));
    await waitFor(() => expect(read).toHaveBeenCalled());
    fake.setSession(1);
    finish();
    await waiting;
    await button('Open the chat with Letter Sorter');
    expect(view.openedChats).toEqual([]);
    expect(view.announced).toEqual([]);
  });

  it('shows how to free a slot instead of the confirmation, and goes on once it is free', async () => {
    const fake = createFakeBots({ own: ownBots(6) });
    const view = open(fake, { packageId: INBOX_ID });
    await screen.findByText('You have no free slot for a bot');
    expect(screen.getByText(/You have 6 bots/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Add bot' })).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: /profile of Bot 3/ }));
    expect(view.openedBots).toEqual([['own-3', 'settings']]);

    fake.setOwn(ownBots(5));
    fireEvent.click(screen.getByRole('button', { name: 'I freed a slot' }));
    expect(await button('Add bot')).toBeTruthy();
  });

  it('makes a new plan after a refusal', async () => {
    const fake = createFakeBots();
    fake.next.apply = 'refused';
    const view = open(fake, { packageId: INBOX_ID });
    fireEvent.click(await button('Add bot'));
    await screen.findByText(/The bot was not added: The plan expired/);
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    fireEvent.click(await button('Add bot'));
    await waitFor(() => expect(view.openedChats).toHaveLength(1));
    expect(fake.calls.apply).toEqual(['bot-plan-1', 'bot-plan-2']);
  });

  it('never makes a second bot when the answer is lost', async () => {
    const fake = createFakeBots();
    fake.next.apply = 'lost';
    const view = open(fake, { packageId: INBOX_ID });
    fireEvent.click(await button('Add bot'));
    await screen.findByText(/the bot may already be added/);
    expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Check' }));
    await waitFor(() => expect(view.openedChats).toHaveLength(1));
    expect(fake.own()).toHaveLength(1);
    expect(fake.calls.plan).toHaveLength(1);
  });

  it('works on a phone', async () => {
    device.touch = true;
    const fake = createFakeBots();
    const view = open(fake);
    fireEvent.click(screen.getByRole('button', { name: 'Add Letter Sorter' }));
    fireEvent.click(await button('Add bot'));
    await waitFor(() => expect(view.openedChats).toHaveLength(1));
  });
});

describe('updating a bot part by part', () => {
  const withUpdate = (): TemplateBot => ({
    botId: 'own-0',
    templateId: INBOX.id,
    withdrawn: false,
    update: {
      version: '1.1.0',
      parts: [
        {
          part: { kind: 'instructions' },
          added: false,
          changedByOwner: true,
          preselected: false,
          text: 'New instructions',
        },
        {
          part: { kind: 'automation', id: 'evening' },
          added: true,
          changedByOwner: false,
          preselected: true,
          automationName: 'Evening summary',
        },
      ],
    },
  });
  const openUpdates = () => {
    const fake = createFakeBots({ own: ownBots(1), installed: [withUpdate()] });
    open(fake, { tab: 'updates' });
    return fake;
  };
  const box = (name: string) =>
    screen.getByRole('checkbox', { name }) as HTMLInputElement;

  it('leaves out a part the owner changed unless they choose it', async () => {
    const fake = openUpdates();
    // Not beside a line that says everything is up to date.
    expect(screen.queryByText('Everything is up to date')).toBeNull();
    expect(box('Instructions').checked).toBe(false);
    expect(box('New automation: Evening summary').checked).toBe(true);
    expect(screen.getByText(/You changed this part/)).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Take the selected' }));
    await waitFor(() => expect(screen.queryByTestId('bot-update')).toBeNull());
    expect(fake.calls.update).toEqual([
      {
        botId: 'own-0',
        version: '1.1.0',
        parts: [{ kind: 'automation', id: 'evening' }],
      },
    ]);
  });

  it('sends the parts as the person chose them', async () => {
    const fake = openUpdates();
    fireEvent.click(box('Instructions'));
    fireEvent.click(box('New automation: Evening summary'));
    fireEvent.click(screen.getByRole('button', { name: 'Take the selected' }));
    await waitFor(() => expect(fake.calls.update).toHaveLength(1));
    expect(fake.calls.update[0]?.parts).toEqual([{ kind: 'instructions' }]);
  });

  it('takes nothing when the person leaves the bot as it is', async () => {
    const fake = openUpdates();
    fireEvent.click(screen.getByRole('button', { name: 'Leave as it is' }));
    await waitFor(() => expect(fake.calls.update).toHaveLength(1));
    expect(fake.calls.update[0]?.parts).toEqual([]);
  });

  it('keeps the offer and says why when it was refused', async () => {
    const fake = openUpdates();
    fake.next.update = 'plan_stale';
    fireEvent.click(screen.getByRole('button', { name: 'Take the selected' }));
    await screen.findByText(/The bot was not updated/);
    expect(screen.getByTestId('bot-update')).toBeTruthy();
  });
});
