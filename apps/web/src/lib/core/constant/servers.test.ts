import { afterEach, describe, expect, it, vi } from 'vitest';
import { staticFileSizedUrl } from './servers';

describe('staticFileSizedUrl', () => {
  it.each([
    'data:image/png;base64,aW1hZ2U=',
    'blob:https://rox.one/avatar-id',
  ])('preserves embedded or local image sources: %s', (url) => {
    expect(staticFileSizedUrl(url, 'small')).toBe(url);
  });

  it('requests a thumbnail for uploaded images', () => {
    expect(
      staticFileSizedUrl('https://static.rox.one/file/avatar-id', 'small')
    ).toBe('https://static.rox.one/file/avatar-id?size=320');
  });
});

afterEach(() => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.resetModules();
});

it('keeps browser image URLs proxied but gives the agent a fetchable hosted URL', async () => {
  vi.stubEnv('MODE', 'development');
  vi.stubEnv('VITE_DEV_PROXY', 'true');
  vi.stubEnv('VITE_LOCAL_SERVERS', '');
  vi.stubGlobal('location', { origin: 'https://localhost:3003' });
  vi.resetModules();
  const { staticFileIdEndpoint, staticFileReferenceEndpoint } = await import(
    './servers'
  );
  expect(staticFileIdEndpoint('test-image')).toBe(
    'https://localhost:3003/__rox_dev/static/file/test-image'
  );
  expect(staticFileReferenceEndpoint('test-image')).toBe(
    'https://static-file-service-dev.rox.one/file/test-image'
  );
});

it('preserves local-stack image references for the local attachment resolver', async () => {
  vi.stubEnv('MODE', 'development');
  vi.stubEnv('VITE_DEV_PROXY', 'true');
  vi.stubEnv('VITE_LOCAL_SERVERS', 'ALL');
  vi.stubEnv('VITE_ROX_SELF_HOSTED_ORIGIN', 'https://deploy.example.test');
  vi.stubEnv('VITE_LOCAL_BACKEND_ORIGIN', 'https://localhost:27709');
  vi.stubGlobal('location', new URL('https://localhost:3003'));
  vi.resetModules();
  const { staticFileReferenceEndpoint } = await import('./servers');
  expect(staticFileReferenceEndpoint('test-image')).toBe(
    'https://localhost:27709/static-file/file/test-image'
  );
});

// Only a self-contained local stack's proxy keeps instances' cookies apart.
// `run_dev` serves the same proxy origin without those rules, and a hosted
// build must never take the handoff even if local settings leaked into it.
it.each([
  {
    name: 'run_local / just stack',
    mode: 'development',
    servers: 'ALL',
    backend: 'same-origin',
    stack: 'true',
    page: 'https://localhost:28009/app/login',
    expected: true,
  },
  {
    name: 'run_dev',
    mode: 'development',
    servers: 'ALL',
    backend: 'same-origin',
    stack: undefined,
    page: 'https://localhost:28009/app/login',
    expected: false,
  },
  {
    name: 'no proxy origin',
    mode: 'development',
    servers: 'ALL',
    backend: undefined,
    stack: 'true',
    page: 'https://localhost:28009/app/login',
    expected: false,
  },
  {
    name: 'hosted dev services',
    mode: 'development',
    servers: '',
    backend: 'same-origin',
    stack: 'true',
    page: 'https://localhost:28009/app/login',
    expected: false,
  },
  {
    name: 'production',
    mode: 'production',
    servers: undefined,
    backend: undefined,
    stack: undefined,
    page: 'https://rox.one/app/login',
    expected: false,
  },
  {
    name: 'production with leaked local settings',
    mode: 'production',
    servers: 'ALL',
    backend: 'same-origin',
    stack: 'true',
    page: 'https://rox.one/app/login',
    expected: false,
  },
])(
  'reports a local stack proxy for $name',
  async ({ mode, servers, backend, stack, page, expected }) => {
    vi.stubEnv('MODE', mode);
    vi.stubEnv('VITE_LOCAL_SERVERS', servers);
    vi.stubEnv('VITE_LOCAL_BACKEND_ORIGIN', backend);
    vi.stubEnv('VITE_LOCAL_STACK', stack);
    vi.stubEnv('VITE_ROX_SELF_HOSTED_ORIGIN', undefined);
    vi.stubGlobal('location', new URL(page));
    vi.resetModules();
    const { usesLocalStackProxy } = await import('./servers');
    expect(usesLocalStackProxy()).toBe(expected);
  }
);

describe('production self-hosted routing', () => {
  function importProductionServers(origin?: string, syncHost?: string) {
    vi.stubEnv('MODE', 'production');
    vi.stubEnv('VITE_ROX_SELF_HOSTED_ORIGIN', origin);
    vi.stubEnv('VITE_SYNC_SERVICE_HOST', syncHost);
    // The module reads these values at import time, after the test stubs them.
    vi.resetModules();
    return import('./servers');
  }

  it('keeps hosted service routing when the opt-in is unset', async () => {
    const { SERVER_HOSTS, SYNC_SERVICE_HOSTS, SYNC_PERMISSION_TOKEN_DSS_HOST } =
      await importProductionServers();
    expect(SERVER_HOSTS['auth-service']).toBe('https://gateway.rox.one/auth');
    expect(SERVER_HOSTS['auth-logout']).toMatch(
      /^https:\/\/auth\.rox\.one\/oauth2\/logout\?/
    );
    expect(SERVER_HOSTS['pdf-service']).toBe('https://pdf-service.rox.one');
    expect(SERVER_HOSTS['websocket-service']).toBe('wss://services.rox.one');
    expect(SYNC_SERVICE_HOSTS).toEqual({
      worker: 'https://sync-service-prod2.roxverse.workers.dev',
      ws: 'wss://sync-service-prod2.roxverse.workers.dev',
    });
    expect(SYNC_PERMISSION_TOKEN_DSS_HOST).toBe('https://gateway.rox.one/dss');
  });

  it('routes all services through the served origin without enabling local auth behavior', async () => {
    const origin = 'https://deploy.example.test:8443';
    const wsOrigin = 'wss://deploy.example.test:8443';
    vi.stubGlobal('location', new URL(`${origin}/app/login`));
    vi.stubEnv('VITE_LOCAL_SERVERS', 'ALL');
    vi.stubEnv('VITE_LOCAL_BACKEND_ORIGIN', 'same-origin');
    vi.stubEnv('VITE_LOCAL_STACK', 'true');
    const {
      SERVER_HOSTS,
      SYNC_SERVICE_HOSTS,
      SYNC_PERMISSION_TOKEN_DSS_HOST,
      usesLocalStackProxy,
    } = await importProductionServers('same-origin');
    expect(SERVER_HOSTS).toEqual({
      'auth-service': `${origin}/auth`,
      'auth-logout': `${origin}/auth-logout`,
      'pdf-service': `${origin}/pdf`,
      'document-storage-service': `${origin}/dss`,
      'websocket-service': `${wsOrigin}/websocket`,
      'cognition-service': `${origin}/cognition`,
      'connection-gateway': `${wsOrigin}/connection-gateway`,
      'notification-service': `${origin}/notification`,
      'static-file': `${origin}/static-file`,
      'unfurl-service': `${origin}/unfurl`,
      'agent-harness': `${origin}/agent-harness`,
      preview: `${origin}/preview`,
      contacts: `${origin}/contacts`,
      'email-service': `${origin}/email`,
      'calendar-service': `${origin}/calendar`,
      'image-proxy-service': `${origin}/image-proxy`,
      'scheduled-action': `${origin}/scheduled-action`,
      'agent-git': `${origin}/agent-git`,
    });
    expect(SYNC_SERVICE_HOSTS).toEqual({
      worker: `${origin}/sync`,
      ws: `${wsOrigin}/sync`,
    });
    expect(SYNC_PERMISSION_TOKEN_DSS_HOST).toBe(`${origin}/dss`);
    expect(usesLocalStackProxy()).toBe(false);
  });

  it('uses an explicit origin without a browser location', async () => {
    vi.stubGlobal('location', undefined);
    const {
      NATIVE_SESSION_SERVICE_URLS,
      SERVER_HOSTS,
      SYNC_SERVICE_HOSTS,
      SYNC_PERMISSION_TOKEN_DSS_HOST,
    } = await importProductionServers('http://[::1]:8090/');
    expect(SERVER_HOSTS['auth-service']).toBe('http://[::1]:8090/auth');
    expect(SERVER_HOSTS['connection-gateway']).toBe(
      'ws://[::1]:8090/connection-gateway'
    );
    expect(SYNC_SERVICE_HOSTS).toEqual({
      worker: 'http://[::1]:8090/sync',
      ws: 'ws://[::1]:8090/sync',
    });
    expect(SYNC_PERMISSION_TOKEN_DSS_HOST).toBe('http://[::1]:8090/dss');
    expect(NATIVE_SESSION_SERVICE_URLS).toContain('http://[::1]:8090/sync');
  });

  it.each([
    {
      origin: undefined,
      dss: 'https://gateway.rox.one/dss',
    },
    {
      origin: 'https://deploy.example.test',
      dss: 'https://deploy.example.test/dss',
    },
  ])(
    'keeps an explicit sync host override paired with $dss',
    async ({ origin, dss }) => {
      const { SYNC_SERVICE_HOSTS, SYNC_PERMISSION_TOKEN_DSS_HOST } =
        await importProductionServers(origin, 'sync.example.test:9443');
      expect(SYNC_SERVICE_HOSTS).toEqual({
        worker: 'https://sync.example.test:9443',
        ws: 'wss://sync.example.test:9443',
      });
      expect(SYNC_PERMISSION_TOKEN_DSS_HOST).toBe(dss);
    }
  );

  it.each([
    '',
    'deploy.example.test',
    'ftp://deploy.example.test',
    'https://user:password@deploy.example.test',
    'https://@deploy.example.test',
    'https://deploy.example.test/app',
    'https://deploy.example.test/app/..',
    'https://deploy.example.test?',
    'https://deploy.example.test#',
    'https://deploy.example.test:invalid',
  ])('fails closed for invalid configuration %j', async (origin) => {
    await expect(importProductionServers(origin)).rejects.toThrow(
      /VITE_ROX_SELF_HOSTED_ORIGIN must be/
    );
  });

  it.each([undefined, new URL('file:///index.html')])(
    'rejects same-origin without an HTTP(S) page: %j',
    async (location) => {
      vi.stubGlobal('location', location);
      await expect(importProductionServers('same-origin')).rejects.toThrow(
        /same-origin requires an HTTP\(S\) page origin/
      );
    }
  );
});
