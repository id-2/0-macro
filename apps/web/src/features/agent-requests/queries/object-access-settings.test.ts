import { QueryClient } from '@tanstack/solid-query';
import { err, ok } from 'neverthrow';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({ fetch: vi.fn() }));
vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: mocks.fetch }));

import type { ObjectAccessGrant } from '../core/object-access-settings';
import { agentRequestKeys } from './keys';
import { answerObjectAccessRequest } from './object-access-requests';
import {
  revokeObjectAccessGrant,
  setObjectAccessLevel,
} from './object-access-settings';

const SCOPE = 'person:1';
const levels = agentRequestKeys.objectAccessDefaults(SCOPE).queryKey;
const grants = agentRequestKeys.objectAccessGrants(SCOPE).queryKey;
const failure = err([{ code: 'SERVER_ERROR', message: '' }]);
const grant: ObjectAccessGrant = {
  id: 'g1',
  agentId: 'agent',
  objectKind: 'document',
  objectId: 'd1',
  taskId: 't1',
  expiresAt: null,
};
let client: QueryClient;

beforeEach(() => {
  client = new QueryClient();
  client.setQueryData(levels, []);
  client.setQueryData(grants, [grant]);
});
afterEach(() => {
  client.clear();
  vi.clearAllMocks();
});

const lower = (level: 'read_content' | 'discover') =>
  setObjectAccessLevel(client, SCOPE, 'agent', 'email_message', level);

it('allows the external model only along with all of the content', async () => {
  mocks.fetch.mockResolvedValue(ok(null));
  for (const [level, externalModel] of [
    ['discover', false],
    ['read_content', true],
  ] as const) {
    expect(await lower(level)).toBe(true);
    expect(JSON.parse(mocks.fetch.mock.lastCall?.[1].body)).toEqual({
      agentId: 'agent',
      objectKind: 'email_message',
      level,
      externalModel,
    });
    expect(client.getQueryData(levels)).toEqual([
      { agentId: 'agent', objectKind: 'email_message', level },
    ]);
  }
});

it('keeps the old level and the grant when the server did not answer', async () => {
  mocks.fetch.mockResolvedValue(failure);
  expect(await lower('discover')).toBe(false);
  expect(await revokeObjectAccessGrant(client, SCOPE, 'g1')).toBe(false);
  expect(client.getQueryData(levels)).toEqual([]);
  expect(client.getQueryData(grants)).toEqual([grant]);
});

it('drops a grant once it was taken back', async () => {
  mocks.fetch.mockResolvedValue(ok(null));
  expect(await revokeObjectAccessGrant(client, SCOPE, 'g1')).toBe(true);
  expect(mocks.fetch.mock.lastCall?.[0]).toMatch(
    /\/object-access\/grants\/g1$/
  );
  expect(client.getQueryData(grants)).toEqual([]);
});

it.each([
  [true, true],
  [false, false],
])('reads the grants again after an approval (%s)', async (approve, stale) => {
  mocks.fetch.mockResolvedValue(
    ok({ id: 'r1', status: approve ? 'approved' : 'denied' })
  );
  const scope = { isCurrent: () => true, signal: new AbortController().signal };
  await answerObjectAccessRequest(client, SCOPE, scope, 'r1', approve);
  expect(client.getQueryState(grants)?.isInvalidated).toBe(stale);
});

it.each([
  ['SERVER_ERROR', true, ['r1']],
  ['SERVER_ERROR', false, ['r1']],
  ['NETWORK_ERROR', true, ['r1']],
  ['CONFLICT', true, []],
])(
  'after %s to an answer (approve: %s) lists %j',
  async (code, approve, left) => {
    const requests = agentRequestKeys.objectAccess(SCOPE).queryKey;
    client.setQueryData(requests, [{ id: 'r1' }]);
    mocks.fetch.mockResolvedValue(err([{ code, message: '' }]));
    const scope = {
      isCurrent: () => true,
      signal: new AbortController().signal,
    };
    const result = await answerObjectAccessRequest(
      client,
      SCOPE,
      scope,
      'r1',
      approve
    );
    expect(result.isErr()).toBe(true);
    expect(
      client.getQueryData<{ id: string }[]>(requests)?.map(({ id }) => id)
    ).toEqual(left);
  }
);
