import { authKeys } from '@queries/auth/keys';
import { queryClient } from '@queries/client';
import {
  type UrlResolver,
  WebsocketBuilder,
  WebsocketConnectionState,
} from '@rox-one/collaboration/websocket';
import { createWebsocketStateSignal } from '@rox-one/collaboration/websocket/solid/state-signal';
import { NOOP_SPAN } from '@rox-one/observability';
import { UnsecuredJWT } from 'jose';
import { createRoot } from 'solid-js';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  socket: vi.fn<(resolver: UrlResolver) => object>(() => ({})),
}));
vi.mock('@rox-one/collaboration/sync-service/socket', () => ({
  createSyncSocket: mocks.socket,
}));
vi.mock('@core/constant/servers', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@core/constant/servers')>()),
  SYNC_SERVICE_HOSTS: { ws: 'wss://sync.test' },
}));
vi.mock('@core/constant/featureFlags', () => ({
  syncViaGateway: { key: 'sync-via-gateway', override: undefined },
  isFeatureEnabled: () => false,
}));
vi.mock('../websocket-url', () => ({
  resolveSyncRouterWsUrl: () => 'ws://dss.test/sync/ws',
}));
vi.mock('@service-storage/client', () => ({ storageServiceClient: {} }));

import {
  createSyncServiceSocket,
  createTokenRefreshingSocket,
} from './helpers';

function signIn(id: string) {
  queryClient.setQueryData(authKeys.userInfo.queryKey, { id });
}

function tokenFor(account: string) {
  return new UnsecuredJWT({ user_id: account }).encode();
}

async function connectToken() {
  return new URL(await resolveUrl()).searchParams.get('token');
}

function resolveUrl() {
  const resolver = mocks.socket.mock.calls.at(-1)![0];
  if (typeof resolver !== 'function')
    throw new Error('Expected lazy URL resolver');
  return resolver();
}

beforeEach(() => {
  vi.clearAllMocks();
  queryClient.clear();
});

describe('deferred document authorization', () => {
  it('reports failed authorization as disconnected rather than waiting for a nonexistent close event', async () => {
    const { ws, state, dispose } = createRoot((dispose) => {
      const ws = new WebsocketBuilder(async () => {
        throw new Error('Offline');
      }).build();
      return { ws, state: createWebsocketStateSignal(ws), dispose };
    });
    try {
      await vi.waitFor(() =>
        expect(state()).toBe(WebsocketConnectionState.Closed)
      );
    } finally {
      ws.close();
      dispose();
    }
  });

  it('never connects without fresh authority or falls back to a previously fetched token', async () => {
    const getToken = vi
      .fn<() => Promise<string | undefined>>()
      .mockRejectedValueOnce(new Error('Offline'))
      .mockResolvedValueOnce('fresh-token')
      .mockResolvedValueOnce(undefined);
    createTokenRefreshingSocket('doc', undefined, getToken);
    await expect(resolveUrl()).rejects.toThrow('Offline');
    expect(new URL(await resolveUrl()).searchParams.get('token')).toBe(
      'fresh-token'
    );
    await expect(resolveUrl()).rejects.toThrow('Unable to authorize');
    expect(getToken).toHaveBeenCalledTimes(3);
  });

  it('does not use a supplied initial token for a session-bound source', async () => {
    const getToken = vi.fn(async () => 'authorized-token');
    createSyncServiceSocket('doc', 'stale-token', {
      getToken,
      isCurrent: () => true,
      canWrite: () => true,
      onInvalidated: () => () => {},
    });
    expect(new URL(await resolveUrl()).searchParams.get('token')).toBe(
      'authorized-token'
    );
    expect(getToken).toHaveBeenCalledOnce();
  });

  it('preserves the existing initial-token path for other callers', async () => {
    const getToken = vi
      .fn<() => Promise<string | undefined>>()
      .mockResolvedValue(undefined);
    createTokenRefreshingSocket('doc', 'initial-token', getToken);
    expect(new URL(await resolveUrl()).searchParams.get('token')).toBe(
      'initial-token'
    );
    expect(getToken).not.toHaveBeenCalled();
    expect(new URL(await resolveUrl()).searchParams.get('token')).toBe(
      'initial-token'
    );
    expect(getToken).toHaveBeenCalledOnce();
  });
});

describe('a page connects only as the account it is open under', () => {
  it('stays disconnected while the browser is signed in to someone else, and returns with its own account', async () => {
    signIn('owner@example.com');
    const mine = tokenFor('Owner@example.com');
    const getToken = vi
      .fn<() => Promise<string | undefined>>()
      .mockResolvedValueOnce(tokenFor('other@example.com'))
      .mockResolvedValueOnce(mine);
    createTokenRefreshingSocket('doc', undefined, getToken);
    // The page may learn of the new sign-in; its editor still holds the
    // first account's edits.
    signIn('other@example.com');
    await expect(resolveUrl()).rejects.toThrow('another account');
    expect(await connectToken()).toBe(mine);
  });

  it('asks for a fresh token instead of using one issued to someone else', async () => {
    signIn('owner@example.com');
    const mine = tokenFor('owner@example.com');
    const theirs = tokenFor('other@example.com');
    createTokenRefreshingSocket('doc', theirs, async () => mine);
    expect(await connectToken()).toBe(mine);
  });

  it('checks the authorization of a document opened from the device', async () => {
    signIn('owner@example.com');
    createSyncServiceSocket('doc', undefined, {
      getToken: async () => tokenFor('other@example.com'),
      isCurrent: () => true,
      canWrite: () => true,
      onInvalidated: () => () => {},
    });
    await expect(resolveUrl()).rejects.toThrow('another account');
  });
});

it('uses the supplied load context for initial and renewed document sockets', async () => {
  const parent = {
    ...NOOP_SPAN,
    traceparent: () =>
      '00-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-bbbbbbbbbbbbbbbb-01',
  };
  createSyncServiceSocket(
    'document',
    undefined,
    {
      isCurrent: () => true,
      canWrite: () => true,
      getToken: async () => 'fresh',
      onInvalidated: () => () => {},
    },
    parent
  );
  expect(await resolveUrl()).toContain(
    '&traceparent=00-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-bbbbbbbbbbbbbbbb-01'
  );
  expect(await resolveUrl()).toContain(
    '&traceparent=00-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-bbbbbbbbbbbbbbbb-01'
  );
});
