import { fetchWithToken } from '@core/util/fetchWithToken';
import { statusError } from '@core/util/safeFetch';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { err, ok } from 'neverthrow';
import { createComponent, createRoot } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type {
  BrowserSource,
  SitesSource,
} from '../context/bot-profile-context';
import { SESSION } from '../tests/fake-browser';
import { useBrowserSource, useSitesSource } from './browser';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

const fetched = vi.mocked(fetchWithToken);
const SECRET = 'secret-key';

let link: string;
let browser: BrowserSource;
let sites: SitesSource;
let dispose: () => void;

function requests() {
  return fetched.mock.calls.map(
    ([url, init]) =>
      `${init?.method} ${String(url).replace(/^.*(?=\/bots\/)/, '')}${init?.body ? ` ${init.body}` : ''}`
  );
}

beforeEach(async () => {
  link = `https://live.browser.run/ui/view?wss=${SECRET}`;
  fetched.mockReset();
  fetched.mockImplementation(async (url, init) => {
    const path = String(url);
    if (init?.method !== 'GET')
      return ok(path.endsWith('/screen') ? { url: link } : {});
    if (path.endsWith('/sites'))
      return ok([{ site: 'example.com', addedAt: '2026-12-01T00:00:00Z' }]);
    if (path.endsWith('/logins')) return ok([]);
    return ok({ available: true, session: SESSION });
  });
  dispose = createRoot((dispose) => {
    createComponent(QueryClientProvider, {
      client: queryClient,
      get children() {
        browser = useBrowserSource(() => 'bot-1');
        sites = useSitesSource(() => 'bot-1');
        return null;
      },
    });
    return dispose;
  });
  await vi.waitFor(() => {
    expect(browser.browser.status()).toBe('ready');
    expect(sites.sites.status()).toBe('ready');
  });
});

afterEach(() => {
  dispose();
  queryClient.clear();
});

it('asks for the screen’s link every time and keeps it nowhere', async () => {
  const logged = ['log', 'info', 'warn', 'error', 'debug'].map((level) =>
    vi.spyOn(console, level as 'log').mockImplementation(() => undefined)
  );
  const before = requests().length;
  expect(await browser.openScreen('s1', 'view')).toEqual({
    ok: true,
    url: link,
  });
  expect(await browser.openScreen('s1', 'view')).toEqual({
    ok: true,
    url: link,
  });
  await browser.openScreen('s1', 'control');

  expect(requests().slice(before)).toEqual([
    'POST /bots/bot-1/browser/sessions/s1/screen {"mode":"view"}',
    'POST /bots/bot-1/browser/sessions/s1/screen {"mode":"view"}',
    'POST /bots/bot-1/browser/sessions/s1/screen {"mode":"control"}',
  ]);
  const kept = [
    ...queryClient
      .getQueryCache()
      .getAll()
      .map(({ queryKey, state }) => ({ queryKey, state })),
    ...queryClient
      .getMutationCache()
      .getAll()
      .map(({ state }) => state),
    { ...localStorage },
    { ...sessionStorage },
    location.href,
    history.state,
    ...logged.flatMap((spy) => spy.mock.calls),
  ];
  // The cache is there to look in, and the link isn't in it.
  expect(JSON.stringify(kept)).toContain('shop.example.com');
  expect(JSON.stringify(kept)).not.toContain(SECRET);
  for (const spy of logged) spy.mockRestore();
});

it('takes no link that is not Cloudflare’s live view', async () => {
  link = 'https://example.com/screen';
  expect(await browser.openScreen('s1', 'view')).toEqual({ ok: false });
});

it('takes control, hands it back and closes, reading the browser again each time', async () => {
  const before = requests().length;
  expect(await browser.take('s1')).toEqual({ ok: true });
  expect(await browser.handBack('s1', 'cancelled')).toEqual({ ok: true });
  await browser.watching('s1');
  expect(await browser.close('s1')).toEqual({ ok: true });

  const after = requests().slice(before);
  expect(after.filter((line) => !line.startsWith('GET'))).toEqual([
    'POST /bots/bot-1/browser/sessions/s1/takeover',
    'POST /bots/bot-1/browser/sessions/s1/handback {"outcome":"cancelled"}',
    'PUT /bots/bot-1/browser/sessions/s1/presence',
    'DELETE /bots/bot-1/browser/sessions/s1',
  ]);
  expect(
    after.filter((line) => line === 'GET /bots/bot-1/browser')
  ).toHaveLength(3);
});

it('changes the sites and says why one was refused', async () => {
  const before = requests().length;
  await sites.add('shop.example.com');
  await sites.remove('example.com');
  await sites.signOut('example.com');
  expect(
    requests()
      .slice(before)
      .filter((line) => !line.startsWith('GET'))
  ).toEqual([
    'PUT /bots/bot-1/browser/sites/shop.example.com',
    'DELETE /bots/bot-1/browser/sites/example.com',
    'DELETE /bots/bot-1/browser/logins/example.com',
  ]);

  fetched.mockImplementationOnce(async (_url, init) => {
    await init?.errorResponseHandler?.(
      Response.json({ message: 'no' }, { status: 400 })
    );
    return err([statusError(400)]);
  });
  expect(await sites.add('rox.one')).toEqual({
    ok: false,
    status: 400,
    message: 'no',
  });
});
