/**
 * @vitest-environment jsdom
 */

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import {
  afterAll,
  afterEach,
  beforeAll,
  describe,
  expect,
  it,
  vi,
} from 'vitest';
import {
  createFakeBrowser,
  REQUEST,
  SESSION,
  WAITING,
} from '../tests/fake-browser';
import { stubNoAnimations } from '../tests/no-animations';
import type { BrowserSession } from './browser';
import { BrowserStatus } from './browser-status';

const phone = vi.hoisted(() => ({ value: false }));
vi.mock('@core/mobile/isMobile', () => ({ isMobile: () => phone.value }));

beforeAll(() => {
  setInterfaceLanguage('en');
  // A closing dialog restores the scroll position, which jsdom can't do.
  vi.stubGlobal('scrollTo', () => undefined);
  stubNoAnimations();
  // A phone's drawer measures itself, which jsdom can't do either.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  );
});
afterEach(() => {
  cleanup();
  phone.value = false;
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
  vi.unstubAllGlobals();
});

function show(session: BrowserSession | null, withRequests = true) {
  const browser = createFakeBrowser({ available: true, session });
  render(() => (
    <BrowserStatus
      source={browser.source}
      botName="Shopper"
      withRequests={withRequests}
    />
  ));
  return browser;
}

const card = () => screen.queryByRole('region', { name: 'Shopper needs you' });
const press = (name: string, within_: HTMLElement = document.body) =>
  fireEvent.click(within(within_).getByRole('button', { name }));
const frame = (root: HTMLElement) =>
  within(root).findByTitle<HTMLIFrameElement>(
    'Live screen of the browser of Shopper'
  );

async function openScreen() {
  press('Open browser');
  return screen.findByRole('dialog', { name: 'Browser of Shopper' });
}

describe('in the chat', () => {
  it('shows nothing without a browser', () => {
    show(null);
    expect(screen.queryByRole('region')).toBeNull();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('leads to the screen of a browser that is open', () => {
    show(SESSION);
    const row = screen.getByRole('region', { name: 'Browser of Shopper' });
    expect(row.textContent).toContain('Shopper is using its browser');
    expect(row.textContent).toContain('shop.example.com');
    expect(within(row).queryByRole('button', { name: 'Take control' })).toBe(
      null
    );
  });

  it('says what the bot needs, with its screen to look at', async () => {
    const browser = show(WAITING);
    const waiting = card();
    if (!waiting) throw new Error('No card');
    expect(waiting.textContent).toContain('Sign in to the shop');
    expect(waiting.textContent).toContain('Waiting on you');
    expect(waiting.textContent).toContain('The bot waits until');
    expect((await frame(waiting)).src).toBe('https://live.browser.run/view/1');
    expect(browser.screens).toEqual(['view']);
  });

  it('takes control in the full view, and folds to one line once handed back', async () => {
    const browser = show(WAITING);
    press('Take control');
    const dialog = await screen.findByRole('dialog', {
      name: 'Browser of Shopper',
    });
    expect((await frame(dialog)).src).toContain('/control/');
    expect(dialog.textContent).toContain('You have control');
    expect(dialog.textContent).toContain('after 10 minutes without input');
    expect(dialog.textContent).toContain('after 60 minutes at most');

    press('Hand back', dialog);
    const line = await screen.findByText(/Taken over and handed back/);
    expect(line.textContent).toContain('Sign in to the shop');
    expect(browser.sent).toEqual(['take', 'handBack:done']);
    expect(card()).toBeNull();
  });

  it('cancels a request nobody took, and hides what is left of it', async () => {
    const browser = show(WAITING);
    press('Cancel request');
    await screen.findByText(/The request was cancelled/);
    expect(browser.sent).toEqual(['handBack:cancelled']);

    press('Hide');
    expect(screen.queryByText(/The request was cancelled/)).toBeNull();
  });

  it.each([
    ['expired', /Nobody took over in time/],
    ['interrupted', /The browser stopped before this was done/],
  ] as const)('says a request %s', (status, text) => {
    const browser = show(WAITING);
    browser.setSession({ ...SESSION, request: { ...REQUEST, status } });
    expect(screen.getByText(text)).toBeTruthy();
    expect(card()).toBeNull();
  });

  it('keeps the card when control can’t be taken', async () => {
    const browser = show(WAITING);
    browser.refuseNext(409);
    press('Take control');
    expect((await screen.findByRole('alert')).textContent).toBe(
      "Couldn't take control. Try again."
    );
    expect(card()).toBeTruthy();
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

it('asks for no link and offers no control where a screen can’t be shown', () => {
  const browser = createFakeBrowser(
    { available: true, session: WAITING },
    false
  );
  render(() => (
    <BrowserStatus source={browser.source} botName="Shopper" withRequests />
  ));
  expect(card()?.textContent).toContain('Open Rox in a web browser');
  expect(screen.queryByRole('button', { name: 'Take control' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Cancel request' })).toBeTruthy();
  expect(browser.screens).toEqual([]);
  expect(document.querySelector('iframe')).toBeNull();
});

it('shows a waiting bot as one row outside its chat', () => {
  show(WAITING, false);
  expect(card()).toBeNull();
  expect(
    screen.getByRole('region', { name: 'Browser of Shopper' }).textContent
  ).toContain('Shopper needs you');
});

describe('the full view', () => {
  it('only watches until control is taken, in a frame that is kept apart', async () => {
    const browser = show(SESSION);
    const dialog = await openScreen();
    const live = await frame(dialog);
    expect(browser.screens).toEqual(['view']);
    expect(live.getAttribute('sandbox')).toBe(
      'allow-scripts allow-same-origin allow-forms'
    );
    expect(live.getAttribute('referrerpolicy')).toBe('no-referrer');
    expect(dialog.textContent).toContain('Shopper has control');
    expect(dialog.textContent).toContain('On shop.example.com');
    expect(dialog.textContent).toContain("Waiting for the bot's screen…");

    fireEvent.load(live);
    await waitFor(() =>
      expect(dialog.textContent).not.toContain('Waiting for the bot')
    );
  });

  it('asks for a new link each time it opens and when told to load again', async () => {
    const browser = show(SESSION);
    let dialog = await openScreen();
    await frame(dialog);
    press('Load the screen again', dialog);
    await waitFor(() => expect(browser.screens).toHaveLength(2));

    press('Close', dialog);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(document.querySelector('iframe')).toBeNull();

    dialog = await openScreen();
    expect((await frame(dialog)).src).toBe('https://live.browser.run/view/3');
  });

  it('offers another try when the screen can’t be shown', async () => {
    const browser = show(SESSION);
    browser.setScreensDown(true);
    const dialog = await openScreen();
    expect((await within(dialog).findByRole('alert')).textContent).toContain(
      "The screen isn't available right now."
    );

    browser.setScreensDown(false);
    press('Retry', dialog);
    expect(await frame(dialog)).toBeTruthy();
  });

  it('is watched before a page is open, which a bank’s site waits for', async () => {
    const browser = show({ ...SESSION, host: null, url: null });
    const dialog = await openScreen();
    expect(dialog.textContent).toContain(
      "Nothing is open in the bot's browser right now."
    );
    fireEvent.load(await frame(dialog));
    await waitFor(() => expect(browser.watched).toEqual(['s1']));

    // The bot goes on, and the screen that is there shows it.
    browser.setSession(SESSION);
    expect(dialog.textContent).not.toContain('Nothing is open');
    expect(browser.screens).toEqual(['view']);
  });

  it('follows a sign-in into its own window and back', async () => {
    const browser = show(SESSION);
    const dialog = await openScreen();
    await frame(dialog);
    browser.setSession({ ...SESSION, tab: 'sign-in' });
    await waitFor(() => expect(browser.screens).toHaveLength(2));
    // A read that couldn't tell changes nothing.
    browser.setSession({ ...SESSION, tab: null });
    browser.setSession({ ...SESSION, tab: 'sign-in' });
    browser.setSession(SESSION);
    await waitFor(() => expect(browser.screens).toHaveLength(3));
  });

  it('says when the browser closes, stops answering or loads', async () => {
    const browser = show(SESSION);
    const dialog = await openScreen();
    browser.setSession(null);
    expect(dialog.textContent).toContain('The browser is closed.');
    expect(document.querySelector('iframe')).toBeNull();

    browser.setStatus('loading');
    expect(dialog.textContent).toContain('Loading the browser');
    browser.setStatus('failed');
    expect(dialog.textContent).toContain("Couldn't load the bot's browser.");
    browser.setSession(SESSION);
    press('Retry', dialog);
    expect(await frame(dialog)).toBeTruthy();
  });

  it('drops the controlling screen and says so when control ends by itself', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    const dialog = await openScreen();
    await frame(dialog);
    expect(browser.screens).toEqual(['control']);

    browser.setSession(SESSION);
    expect(dialog.textContent).toContain('You no longer have control');
    await waitFor(() => expect(browser.screens).toEqual(['control', 'view']));
  });

  it('drops the controlling screen once handed back, even if the browser is not read again', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    browser.source.handBack = async () => ({ ok: true });
    const dialog = await openScreen();
    expect((await frame(dialog)).src).toContain('/control/');

    press('Hand back', dialog);
    await waitFor(() => expect(browser.screens).toEqual(['control', 'view']));
    expect((await frame(dialog)).src).toContain('/view/');
  });

  it('says where the browser can be handed back when it is refused', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    const dialog = await openScreen();
    browser.refuseNext(409);
    press('Hand back', dialog);
    expect((await within(dialog).findByRole('alert')).textContent).toContain(
      "a site from the bot's list"
    );
    expect(dialog.textContent).toContain('You have control');
    expect(dialog.textContent).not.toContain('You no longer have control');

    press('Hand back without saving', dialog);
    await waitFor(() =>
      expect(browser.sent).toEqual(['handBack:done', 'handBack:cancelled'])
    );
  });

  it('asks before leaving with control', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    const dialog = await openScreen();
    press('Close', dialog);
    const question = await screen.findByRole('dialog', {
      name: 'Hand the browser back?',
    });
    expect(browser.sent).toEqual([]);

    press('Hand back', question);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(browser.sent).toEqual(['handBack:done']);
  });

  it('says control had ended, not that the page is wrong, when handed back too late', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    browser.source.handBack = async () => {
      // The server took it back before the press; the read after it says so.
      browser.setSession(SESSION);
      return { ok: false, status: 409 };
    };
    const dialog = await openScreen();
    press('Hand back', dialog);
    await waitFor(() =>
      expect(dialog.textContent).toContain('You no longer have control')
    );
    expect(within(dialog).queryByRole('alert')).toBeNull();
  });

  it('says nothing of lost control when another browser takes the place of one that was held', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    const dialog = await openScreen();
    browser.setSession({ ...SESSION, id: 's2' });
    expect(dialog.textContent).toContain('Shopper has control');
    expect(dialog.textContent).not.toContain('You no longer have control');
  });

  it('asks before closing the browser of a bot at work', async () => {
    const browser = show(SESSION);
    const dialog = await openScreen();
    press('Close browser', dialog);
    const question = await screen.findByRole('dialog', {
      name: "Close the bot's browser?",
    });
    expect(browser.sent).toEqual([]);

    browser.refuseNext(503);
    press('Close browser', question);
    await waitFor(() =>
      expect(dialog.textContent).toContain("Couldn't close the browser.")
    );
    await waitFor(() => expect(question.isConnected).toBe(false));
    expect(document.querySelector('iframe')).toBeTruthy();

    press('Close browser', dialog);
    press(
      'Close browser',
      await screen.findByRole('dialog', { name: "Close the bot's browser?" })
    );
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(browser.sent).toEqual(['close', 'close']);
    expect(document.querySelector('iframe')).toBeNull();
    expect(screen.queryByRole('region')).toBeNull();
  });

  it('closes at once while the owner has it, even if the browser is not read again', async () => {
    const browser = show({ ...SESSION, state: 'taken' });
    const closed: string[] = [];
    browser.source.close = async (id) => {
      closed.push(id);
      return { ok: true };
    };
    const dialog = await openScreen();
    expect((await frame(dialog)).src).toContain('/control/');
    press('Close browser', dialog);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(closed).toEqual(['s1']);
    expect(document.querySelector('iframe')).toBeNull();
    expect(screen.queryByRole('region')).toBeNull();
  });

  it('gives the focus back to the button that opened it', async () => {
    show(SESSION);
    const opener = screen.getByRole('button', { name: 'Open browser' });
    opener.focus();
    press('Close', await openScreen());
    await waitFor(() => expect(document.activeElement).toBe(opener));
  });

  it('stays open on a phone when a question over it is answered', async () => {
    phone.value = true;
    const browser = show(SESSION);
    const dialog = await openScreen();
    press('Close browser', dialog);
    const keep = await screen.findByRole('button', { name: 'Keep it open' });
    fireEvent.pointerDown(keep);
    fireEvent.click(keep);
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Keep it open' })).toBeNull()
    );
    expect(dialog.isConnected).toBe(true);
    expect(browser.sent).toEqual([]);
  });
});
