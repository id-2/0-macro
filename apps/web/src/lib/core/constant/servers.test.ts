import { afterEach, describe, expect, it, vi } from 'vitest';
import { staticFileSizedUrl } from './servers';

describe('staticFileSizedUrl', () => {
  it.each(['data:image/png;base64,aW1hZ2U=', 'blob:https://rox.one/avatar-id'])(
    'preserves embedded or local image sources: %s',
    (url) => {
      expect(staticFileSizedUrl(url, 'small')).toBe(url);
    }
  );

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
    'https://localhost:3003/__macro_dev/static/file/test-image'
  );
  expect(staticFileReferenceEndpoint('test-image')).toBe(
    'https://static-file-service-dev.rox.one/file/test-image'
  );
});

it('preserves local-stack image references for the local attachment resolver', async () => {
  vi.stubEnv('MODE', 'development');
  vi.stubEnv('VITE_DEV_PROXY', 'true');
  vi.stubEnv('VITE_LOCAL_SERVERS', 'ALL');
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
    vi.stubGlobal('location', new URL(page));
    vi.resetModules();
    const { usesLocalStackProxy } = await import('./servers');
    expect(usesLocalStackProxy()).toBe(expected);
  }
);

it('routes a self-hosted production bundle through its one public origin', async () => {
  vi.stubEnv('MODE', 'production');
  vi.stubEnv('VITE_ROX_SELF_HOSTED_ORIGIN', 'https://app.example.test');
  vi.stubGlobal('location', new URL('tauri://localhost/app/login'));
  vi.resetModules();
  const {
    SERVER_HOSTS,
    SYNC_SERVICE_HOSTS,
    SYNC_PERMISSION_TOKEN_DSS_HOST,
    NATIVE_SESSION_SERVICE_URLS,
  } = await import('./servers');

  const hosts = [
    ...Object.values(SERVER_HOSTS),
    ...Object.values(SYNC_SERVICE_HOSTS),
    ...NATIVE_SESSION_SERVICE_URLS,
  ].map((url) => new URL(url).host);
  expect(new Set(hosts)).toEqual(new Set(['app.example.test']));
  expect(SERVER_HOSTS['connection-gateway']).toBe(
    'wss://app.example.test/connection-gateway'
  );
  expect(SYNC_PERMISSION_TOKEN_DSS_HOST).toBe('https://app.example.test/dss');
});

it('resolves a same-origin production bundle to the page it is served from', async () => {
  vi.stubEnv('MODE', 'production');
  vi.stubEnv('VITE_ROX_SELF_HOSTED_ORIGIN', 'same-origin');
  vi.stubGlobal('location', new URL('https://app.example.test/app'));
  vi.resetModules();
  const { SERVER_HOSTS } = await import('./servers');
  expect(SERVER_HOSTS['auth-service']).toBe('https://app.example.test/auth');
});

it('rejects a self-hosted origin that carries a path', async () => {
  vi.stubEnv('MODE', 'production');
  vi.stubEnv('VITE_ROX_SELF_HOSTED_ORIGIN', 'https://app.example.test/app');
  vi.resetModules();
  await expect(import('./servers')).rejects.toThrow(
    /VITE_ROX_SELF_HOSTED_ORIGIN must be/
  );
});

it.each([
  ['https://app.example.test', 'https://app.example.test/app/login'],
  ['http://localhost:8090', 'http://localhost:3000'],
  ['http://alice.localhost:8090', 'http://localhost:3000'],
])('ends a sign-out on %s at %s', async (origin, expected) => {
  vi.stubEnv('MODE', 'development');
  vi.stubEnv('VITE_LOCAL_SERVERS', 'ALL');
  vi.stubEnv('VITE_LOCAL_BACKEND_ORIGIN', origin);
  vi.stubGlobal('window', { location: new URL(origin) });
  vi.resetModules();
  const { SERVER_HOSTS } = await import('./servers');
  expect(SERVER_HOSTS['auth-logout']).toBe(expected);
});
