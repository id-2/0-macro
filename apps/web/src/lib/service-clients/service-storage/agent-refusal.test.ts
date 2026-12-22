import { fetchWithToken } from '@core/util/fetchWithToken';
import { ok } from 'neverthrow';
import { expect, it, vi } from 'vitest';
import {
  BOT_LIMIT_REACHED,
  HANDLE_RESERVED,
  HANDLE_TAKEN,
  storageServiceClient,
} from './client';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

it.each([
  [409, { message: 'full', code: 'bot_limit_reached' }, BOT_LIMIT_REACHED],
  [409, { message: 'taken', code: 'handle_taken' }, HANDLE_TAKEN],
  [400, { message: '@rox is reserved for a built-in agent' }, HANDLE_RESERVED],
  [400, { message: 'agent name must not be empty' }, 'HTTP_ERROR'],
  [409, { message: 'changed since' }, 'CONFLICT'],
  [409, 'not json', 'CONFLICT'],
])('tells why an agent was not saved: %i %j', async (status, body, code) => {
  vi.mocked(fetchWithToken).mockResolvedValue(ok({}));
  await storageServiceClient.createAgent(
    {} as Parameters<typeof storageServiceClient.createAgent>[0]
  );
  await storageServiceClient.updateAgent(
    {} as Parameters<typeof storageServiceClient.updateAgent>[0]
  );

  const answer = () =>
    new Response(typeof body === 'string' ? body : JSON.stringify(body), {
      status,
    });
  for (const [, init] of vi.mocked(fetchWithToken).mock.calls.slice(-2)) {
    const error = await init?.errorResponseHandler?.(answer());
    expect(error?.code).toBe(code);
  }
});
