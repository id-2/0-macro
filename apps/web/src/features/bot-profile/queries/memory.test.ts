import { fetchWithToken } from '@core/util/fetchWithToken';
import { statusError } from '@core/util/safeFetch';
import { queryClient } from '@queries/client';
import { QueryClientProvider } from '@tanstack/solid-query';
import { err, ok } from 'neverthrow';
import { createComponent, createRoot } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { MemorySource } from '../context/bot-profile-context';
import { entryText } from '../core/memory';
import { useMemorySource } from './memory';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

const fetched = vi.mocked(fetchWithToken);
const MEMORY = {
  general: { revision: 7, entries: [{ line: 3, content: 'Shared' }] },
  bot: null,
};

let source: MemorySource;
let dispose: () => void;

/** The requests sent, without the host in front of each path. */
function requests() {
  return fetched.mock.calls.map(([url, init]) => ({
    path: String(url).replace(/^.*(?=\/memory)/, ''),
    method: init?.method,
    body: init?.body ? JSON.parse(String(init.body)) : undefined,
  }));
}

beforeEach(async () => {
  fetched.mockReset();
  fetched.mockResolvedValue(ok(MEMORY));
  dispose = createRoot((dispose) => {
    createComponent(QueryClientProvider, {
      client: queryClient,
      get children() {
        source = useMemorySource(() => 'bot-1');
        return null;
      },
    });
    return dispose;
  });
  await vi.waitFor(() => expect(source.memory.status()).toBe('ready'));
});

afterEach(() => {
  dispose();
  queryClient.clear();
});

it('reads a bot that remembers nothing as an empty list', () => {
  expect(requests()).toEqual([
    { path: '/memory/entries?botId=bot-1', method: 'GET', body: undefined },
  ]);
  expect(source.memory.data()).toEqual({ shared: MEMORY.general, own: [] });
});

it('bases a shared edit on the line and revision it was given, then reads again', async () => {
  expect(await source.editShared(3, 7, 'New')).toEqual({ ok: true });

  expect(requests().slice(1)).toEqual([
    {
      path: '/memory/explicit',
      method: 'PATCH',
      body: {
        revision: 7,
        edit: { action: 'replace', line: 3, content: 'New' },
      },
    },
    { path: '/memory/entries?botId=bot-1', method: 'GET', body: undefined },
  ]);
});

it('says why an edit was refused, and reads the memory again', async () => {
  fetched.mockImplementationOnce(async (_url, init) => {
    const response = Response.json({ error: 'stale' }, { status: 409 });
    await init?.errorResponseHandler?.(response);
    return err([statusError(409)]);
  });

  expect(await source.removeShared(3, 6)).toEqual({
    ok: false,
    status: 409,
    message: 'stale',
  });
  expect(requests().at(-1)?.method).toBe('GET');
});

it('keeps pasted paragraphs on one memory line', () => {
  expect(entryText('a\rb\r\nc\u2028d\u2029e')).toBe('a b c d e');
});
