import { fetchWithToken } from '@core/util/fetchWithToken';
import { ok } from 'neverthrow';
import { expect, it, vi } from 'vitest';
import { BOT_LIMIT_REACHED, storageServiceClient } from './client';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

it.each([
  [{ message: 'full', code: 'bot_limit_reached' }, BOT_LIMIT_REACHED],
  [{ message: 'taken', code: 'handle_taken' }, 'CONFLICT'],
  ['not json', 'CONFLICT'],
])('tells a full bot limit from another conflict', async (body, code) => {
  vi.mocked(fetchWithToken).mockResolvedValue(ok({}));
  await storageServiceClient.createAgent(
    {} as Parameters<typeof storageServiceClient.createAgent>[0]
  );
  const refusal = vi
    .mocked(fetchWithToken)
    .mock.calls.at(-1)?.[1]?.errorResponseHandler;

  const error = await refusal?.(
    new Response(typeof body === 'string' ? body : JSON.stringify(body), {
      status: 409,
    })
  );

  expect(error?.code).toBe(code);
});
