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
  openSocket: () => ({
    connectionState: 0,
    addEventListener: () => {},
    removeEventListener: () => {},
    startHeartbeat: () => {},
    reconnectIfDisconnected: () => {},
    send: () => true,
    close: () => {},
  }),
  viaGateway: false,
  attach: vi.fn(),
  socket: vi.fn<(resolver: UrlResolver) => object>(() => ({})),
}));
vi.mock('@rox-one/collaboration/sync-service/socket', () => ({
  createSyncSocket: mocks.socket,
}));
vi.mock('@rox-one/collaboration/sync-service/router', () => ({
  SyncRouterTransport: class {
    attach = (documentId: string) => {
      mocks.attach(this, documentId);
      return mocks.openSocket();
    };
  },
}));
vi.mock('@core/constant/servers', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@core/constant/servers')>()),
  SYNC_SERVICE_HOSTS: { ws: 'wss://sync.test' },
}));
vi.mock('@core/constant/featureFlags', () => ({
  syncViaGateway: { key: 'sync-via-gateway', override: undefined },
  isFeatureEnabled: () => mocks.viaGateway,
}));
vi.mock('../websocket-url', () => ({
  resolveSyncRouterWsUrl: () => 'ws://dss.test/sync/ws',
}));
vi.mock('@service-storage/client', () => ({ storageServiceClient: {} }));

import {
  createSyncServiceSocket,
  createSyncServiceSource,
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
  mocks.viaGateway = false;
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
    createTokenRefreshingSocket('doc', undefined, getToken, 'me');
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
    createTokenRefreshingSocket('doc', 'initial-token', getToken, 'me');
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

describe('a connection sends the edits of one account', () => {
  it('stays disconnected while the browser is signed in to someone else, and returns with its own account', async () => {
    const mine = tokenFor('Owner@example.com');
    const getToken = vi
      .fn<() => Promise<string | undefined>>()
      .mockResolvedValueOnce(tokenFor('other@example.com'))
      .mockResolvedValueOnce(mine);
    // The page already shows the new sign-in; the editor opened before it.
    signIn('other@example.com');
    createTokenRefreshingSocket(
      'doc',
      undefined,
      getToken,
      'owner@example.com'
    );
    await expect(resolveUrl()).rejects.toThrow('another account');
    expect(await connectToken()).toBe(mine);
  });

  it('asks for a fresh token instead of using one issued to someone else', async () => {
    const mine = tokenFor('owner@example.com');
    const theirs = tokenFor('other@example.com');
    createTokenRefreshingSocket(
      'doc',
      theirs,
      async () => mine,
      'owner@example.com'
    );
    expect(await connectToken()).toBe(mine);
  });

  it('settles on the first account a token names when the page knows none', async () => {
    const first = tokenFor('first@example.com');
    const getToken = async () => tokenFor('second@example.com');
    createTokenRefreshingSocket('doc', first, getToken, undefined);
    expect(await connectToken()).toBe(first);
    await expect(resolveUrl()).rejects.toThrow('another account');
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

describe('a document source names the account it sends for', () => {
  beforeEach(() => {
    mocks.socket.mockImplementationOnce(mocks.openSocket);
  });

  const accountOf = (token: string | undefined) =>
    createRoot((dispose) => {
      const { account } = createSyncServiceSource('doc', token);
      dispose();
      return account;
    });

  it('is the signed-in account, even with a token kept from the one before', () => {
    signIn('me@example.com');
    expect(accountOf(tokenFor('before@example.com'))).toBe('me@example.com');
  });

  it('is the account the token names while the page is loading its user', () => {
    expect(accountOf(tokenFor('me@example.com'))).toBe('me@example.com');
  });
});

it('gives each account its own gateway route to a document', () => {
  mocks.viaGateway = true;
  const open = (account: string) =>
    createRoot((dispose) => {
      createSyncServiceSource('doc', undefined, undefined, undefined, account);
      dispose();
      return mocks.attach.mock.lastCall?.[0];
    });
  const first = open('first@example.com');
  expect(open('second@example.com')).not.toBe(first);
  expect(open('first@example.com')).toBe(first);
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
