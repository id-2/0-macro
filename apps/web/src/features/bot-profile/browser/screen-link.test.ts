/**
 * @vitest-environment jsdom
 */

import { createRoot, createSignal } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { ScreenLink } from '../context/bot-profile-context';
import { createScreenLink, type ScreenTarget } from './screen-link';

const VIEW: ScreenTarget = {
  sessionId: 's1',
  mode: 'view',
  round: 0,
  tab: 'first',
};

let dispose = () => {};
let hidden = false;

beforeEach(() => {
  vi.useFakeTimers();
  hidden = false;
  vi.spyOn(document, 'hidden', 'get').mockImplementation(() => hidden);
});
afterEach(() => {
  dispose();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

function setHidden(value: boolean) {
  hidden = value;
  document.dispatchEvent(new Event('visibilitychange'));
}

/** Lets answers that are ready arrive. */
const settle = () => vi.advanceTimersByTimeAsync(0);

function open(answer?: () => Promise<ScreenLink>) {
  const [target, setTarget] = createSignal<ScreenTarget | undefined>(VIEW);
  const asked: string[] = [];
  const watched: string[] = [];
  const link = createRoot((end) => {
    dispose = end;
    return createScreenLink({
      target,
      open: async (sessionId, mode) => {
        asked.push(`${sessionId}:${mode}`);
        if (answer) return answer();
        return {
          ok: true,
          url: `https://live.browser.run/${asked.length}`,
        };
      },
      watching: async (sessionId) => {
        watched.push(sessionId);
      },
    });
  });
  const show = async () => {
    await settle();
    link.loaded(link.url() ?? '');
  };
  return { link, setTarget, asked, watched, show };
}

it('asks for a new link for each opening and mode, and forgets it on closing', async () => {
  const { link, setTarget, asked, show } = open();
  expect(link.phase()).toBe('starting');
  await show();
  expect(link.phase()).toBe('shown');
  expect(link.url()).toBe('https://live.browser.run/1');

  setTarget(undefined);
  expect([link.phase(), link.url()]).toEqual(['closed', undefined]);
  setTarget(VIEW);
  await settle();
  expect(link.url()).toBe('https://live.browser.run/2');

  setTarget({ ...VIEW, mode: 'control' });
  expect(link.url()).toBeUndefined();
  await settle();
  expect(asked).toEqual(['s1:view', 's1:view', 's1:control']);

  dispose();
  expect(link.url()).toBeUndefined();
});

it('keeps the screen while polls say the same', async () => {
  const { setTarget, asked, show } = open();
  await show();
  setTarget({ ...VIEW });
  await settle();
  expect(asked).toHaveLength(1);
});

it('asks for a new link when another tab comes on screen, and back', async () => {
  const { setTarget, asked, show } = open();
  await show();
  setTarget({ ...VIEW, tab: 'sign-in' });
  await show();
  expect(asked).toHaveLength(2);
  setTarget(VIEW);
  await show();
  expect(asked).toHaveLength(3);
});

it('drops a link that arrives after the screen closed', async () => {
  let answer: (link: ScreenLink) => void = () => {};
  const { link, setTarget } = open(
    () =>
      new Promise((resolve) => {
        answer = resolve;
      })
  );
  setTarget(undefined);
  answer({ ok: true, url: 'https://live.browser.run/late' });
  await settle();
  expect([link.phase(), link.url()]).toEqual(['closed', undefined]);
});

it('fails when no link is given or the screen never loads, and tries again', async () => {
  let given: ScreenLink = { ok: false };
  const { link } = open(async () => given);
  await settle();
  expect(link.phase()).toBe('failed');

  given = { ok: true, url: 'https://live.browser.run/a' };
  link.renew();
  await settle();
  expect(link.phase()).toBe('loading');
  await vi.advanceTimersByTimeAsync(20_000);
  expect([link.phase(), link.url()]).toEqual(['failed', undefined]);
});

it('gets a new link after a long time in the background or offline', async () => {
  const { asked, show } = open();
  await show();

  setHidden(true);
  await vi.advanceTimersByTimeAsync(10_000);
  setHidden(false);
  await show();
  expect(asked).toHaveLength(1);

  setHidden(true);
  await vi.advanceTimersByTimeAsync(60_000);
  setHidden(false);
  await show();
  expect(asked).toHaveLength(2);

  window.dispatchEvent(new Event('online'));
  await show();
  expect(asked).toHaveLength(3);
});

it('says the owner watches only while the screen shows and is visible', async () => {
  const { watched, show, setTarget } = open();
  await settle();
  expect(watched).toEqual([]);

  await show();
  expect(watched).toEqual(['s1']);
  await vi.advanceTimersByTimeAsync(40_000);
  expect(watched).toHaveLength(3);

  setHidden(true);
  await vi.advanceTimersByTimeAsync(30_000);
  expect(watched).toHaveLength(3);
  setHidden(false);
  expect(watched).toHaveLength(4);

  setTarget(undefined);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(watched).toHaveLength(4);
});
