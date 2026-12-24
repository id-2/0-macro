import type { Capability } from '@rox-one/extension-sdk';
import { createRoot } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import {
  CONTROL_ENABLED,
  CONTROL_ID,
  CONTROL_MANIFEST,
  controlEntries,
  createControlSpies,
  createFakeCommands,
  createFakeEnablement,
  profileSet,
} from '../tests/control-package';
import {
  type BrokerRequest,
  type PackagePolicy,
  postBrokeredCardAnswer,
} from './broker';
import { createExtensionHost } from './host';
import { createPackageHost, type PackageHostInput } from './package-host';
import { createSidebarGroupRegistry } from './sidebar-groups';
import {
  createStyleSlotManager,
  isSafeCssTokenValue,
  isValidCssTokenName,
  type StyleTargetSurface,
} from './style-slots';

function fakeSurface(initial: Record<string, string> = {}): {
  surface: StyleTargetSurface;
  props: Map<string, string>;
} {
  const props = new Map<string, string>(Object.entries(initial));
  return {
    props,
    surface: {
      getPropertyValue: (name) => props.get(name) ?? '',
      setProperty: (name, value) => {
        props.set(name, value);
      },
      removeProperty: (name) => {
        props.delete(name);
      },
    },
  };
}

describe('styleSlot reversible CSS-token hook (B07 / B20)', () => {
  it('applies allowlisted tokens and reverts cleanly to exact prior DOM values on disable', () => {
    const { surface, props } = fakeSurface({ '--rox-chat-bg': '#ffffff' });
    const manager = createStyleSlotManager(surface);

    const applied = manager.apply({
      key: 'rox.chat-styling/chat-theme',
      slot: 'chat-surface',
      allowedTokens: ['--rox-chat-bg', '--rox-chat-bubble-radius'],
      tokens: {
        '--rox-chat-bg': '#18181b',
        '--rox-chat-bubble-radius': '14px',
      },
    });

    expect(props.get('--rox-chat-bg')).toBe('#18181b');
    expect(props.get('--rox-chat-bubble-radius')).toBe('14px');
    expect(manager.activeKeys()).toEqual(['rox.chat-styling/chat-theme']);

    // Disable / dispose reverts existing token and removes newly added token.
    applied.dispose();
    expect(props.get('--rox-chat-bg')).toBe('#ffffff');
    expect(props.has('--rox-chat-bubble-radius')).toBe(false);
    expect(manager.activeKeys()).toEqual([]);
  });

  it('rejects non-allowlisted CSS tokens and CSS injection payloads without mutating the DOM', () => {
    const { surface, props } = fakeSurface({ '--rox-chat-bg': '#ffffff' });
    const manager = createStyleSlotManager(surface);

    expect(isValidCssTokenName('--rox-chat-bg')).toBe(true);
    expect(isValidCssTokenName('--rox-ext-accent')).toBe(true);
    expect(isValidCssTokenName('--color-shell-bg')).toBe(false);

    expect(isSafeCssTokenValue('#18181b')).toBe(true);
    expect(isSafeCssTokenValue('url(https://evil.example/a.png)')).toBe(false);
    expect(isSafeCssTokenValue('expression(alert(1))')).toBe(false);
    expect(isSafeCssTokenValue('red; position: fixed')).toBe(false);

    expect(() =>
      manager.apply({
        key: 'acme.evil/bad-token',
        slot: 'chat-surface',
        allowedTokens: ['--rox-chat-bg'],
        tokens: { '--color-shell-bg': 'black' },
      })
    ).toThrow(/Disallowed CSS token/);

    expect(() =>
      manager.apply({
        key: 'acme.evil/bad-value',
        slot: 'chat-surface',
        allowedTokens: ['--rox-chat-bg'],
        tokens: { '--rox-chat-bg': 'url(https://evil.example/x.svg)' },
      })
    ).toThrow(/Unsafe CSS token value/);

    // Original DOM value untouched.
    expect(props.get('--rox-chat-bg')).toBe('#ffffff');
  });
});

describe('sidebarGroup and bulk-action hook (B08 / B16)', () => {
  it('registers groups + bulk actions per target and leaves zero residue on disable', async () => {
    const registry = createSidebarGroupRegistry();
    const bulkExecuted: string[][] = [];

    const unregister = registry.register({
      key: 'rox.conversation-groups/conv-groups',
      packageId: 'rox.conversation-groups',
      target: 'conversations',
      supportsBulkActions: true,
      resolve: (items) => ({
        groups: [
          {
            id: 'pinned',
            label: 'Pinned',
            itemIds: items.map((i) => i.id),
            badgeCount: items.length,
          },
        ],
        bulkActions: [
          {
            id: 'archive-all',
            label: 'Archive selected',
            run: (ids) => {
              bulkExecuted.push([...ids]);
            },
          },
        ],
      }),
    });

    const items = [
      { type: 'agent-session' as const, id: 's1', title: 'Session 1' },
      { type: 'agent-session' as const, id: 's2', title: 'Session 2' },
    ];
    const projected = await registry.resolveFor('conversations', items);
    expect(projected.groups).toHaveLength(1);
    expect(projected.groups[0]?.itemIds).toEqual(['s1', 's2']);
    expect(projected.bulkActions).toHaveLength(1);

    await projected.bulkActions[0]?.run(['s1', 's2']);
    expect(bulkExecuted).toEqual([['s1', 's2']]);

    // Unrelated target sees nothing.
    const tasksProj = await registry.resolveFor('tasks', items);
    expect(tasksProj.groups).toHaveLength(0);

    // Disabling leaves zero groups and zero bulk actions.
    unregister();
    expect(registry.count()).toBe(0);
    const afterDisable = await registry.resolveFor('conversations', items);
    expect(afterDisable.groups).toHaveLength(0);
    expect(afterDisable.bulkActions).toHaveLength(0);
  });
});

describe('activation-bound package policy', () => {
  const denied = { code: 'permission_denied' };

  function fixture(packagePolicy?: PackagePolicy) {
    const controller = new AbortController();
    const requests: BrokerRequest[] = [];
    const declared: Capability[] = [
      'tasks.read',
      'tasks.write',
      'sessions.read',
      'sessions.start',
      'sessions.link',
      'ui.split',
    ];
    const grants: Capability[] = [...declared, 'documents.read'];
    const input = {
      manifest: {
        id: 'sample.viewer',
        version: '1.0.0',
        permissions: declared.map((capability) => ({
          capability,
          reasonKey: 'test',
        })),
        settings: [
          { type: 'boolean', default: false, key: 'flag', labelKey: 'flag' },
        ],
      },
      profileId: 'profile-a',
      installId: 'install-a',
      packagePolicy,
      signal: controller.signal,
      locale: 'en',
      granted: () => grants,
      translate: (key) => key,
      open: async () => {},
      onDispose: () => {},
      transport: {
        send: async (request) => {
          requests.push(request);
          return { status: 200, body: { value: true, revision: 1, keys: [] } };
        },
      },
    } satisfies PackageHostInput;
    return {
      input,
      host: createPackageHost(input),
      requests,
      grants,
      controller,
    };
  }

  it('intersects the live policy with grants and declarations on every call', async () => {
    const rights = new Set<Capability>(['tasks.read', 'documents.read']);
    const { host, requests, grants, controller } = fixture(() => rights);
    expect(host.permissions.has('tasks.read')).toBe(true);
    expect(host.permissions.has('documents.read')).toBe(false);
    await host.data.tasks.get('task');
    rights.delete('tasks.read');
    expect(host.permissions.has('tasks.read')).toBe(false);
    await expect(host.data.tasks.get('task')).rejects.toMatchObject(denied);
    rights.add('tasks.read');
    grants.length = 0;
    await expect(host.data.tasks.get('task')).rejects.toMatchObject(denied);
    grants.push('tasks.read');
    controller.abort();
    expect(host.permissions.has('tasks.read')).toBe(false);
    await expect(host.data.tasks.get('task')).rejects.toMatchObject({
      code: 'deactivated',
    });
    expect(requests).toHaveLength(1);
  });

  it('denies other profiles, packages, installs and failed lookups before transport', async () => {
    const { input, host, requests } = fixture(
      ({ packageId, profileId, installId }) =>
        packageId === 'sample.viewer' &&
        profileId === 'profile-a' &&
        installId === 'install-a'
          ? new Set(['tasks.read'])
          : undefined
    );
    await host.data.tasks.get('task');
    for (const override of [
      { profileId: 'profile-b' },
      { installId: 'install-b' },
      { manifest: { ...input.manifest, id: 'sample.other' } },
      {
        packagePolicy: () => {
          throw new Error('unavailable');
        },
      },
    ]) {
      const other = createPackageHost({ ...input, ...override });
      expect(Reflect.set(other.context, 'profileId', 'profile-a')).toBe(false);
      await expect(other.data.tasks.get('task')).rejects.toMatchObject(denied);
    }
    expect(requests).toHaveLength(1);
  });

  it('separates local reads from storage and settings writes', async () => {
    const rights = new Set<'storage.read' | 'storage.write' | 'settings.write'>(
      ['storage.read']
    );
    const { host, requests, input } = fixture(() => rights);
    const saved: string[] = [];
    const custom = createPackageHost({
      ...input,
      saveSetting: async (key) => {
        saved.push(key);
      },
    });
    await host.storage.get('draft');
    await host.storage.list();
    await expect(host.storage.set('draft', true)).rejects.toMatchObject(denied);
    await expect(host.storage.delete('draft')).rejects.toMatchObject(denied);
    await expect(host.settings.set('flag', true)).rejects.toMatchObject(denied);
    await expect(custom.settings.set('flag', true)).rejects.toMatchObject(
      denied
    );
    expect(saved).toEqual([]);
    expect(requests).toHaveLength(2);
    rights.add('storage.write');
    rights.add('settings.write');
    await host.storage.set('draft', true);
    await host.settings.set('flag', true);
    await custom.settings.set('flag', true);
    expect(saved).toEqual(['flag']);
    expect(requests).toHaveLength(4);
  });

  it('gates opening a split before invoking the host opener', async () => {
    const rights = new Set<Capability>();
    const { input } = fixture(() => rights);
    const opened: string[] = [];
    const host = createPackageHost({
      ...input,
      openBeside: (target) => {
        opened.push(target.id);
      },
    });
    const split = () =>
      host.ui.openBeside(
        { type: 'task', id: 'a', title: 'A' },
        { type: 'task', id: 'b', title: 'B' }
      );
    await expect(split()).rejects.toMatchObject(denied);
    expect(opened).toEqual([]);
    rights.add('ui.split');
    await split();
    expect(opened).toEqual(['a']);
  });

  it('creates documents only of declared file types with documents.write', async () => {
    const rights = new Set<Capability>(['documents.write']);
    const { input, grants } = fixture(() => rights);
    const created: string[] = [];
    const host = createPackageHost({
      ...input,
      manifest: {
        ...input.manifest,
        permissions: [
          ...input.manifest.permissions,
          { capability: 'documents.write', reasonKey: 'test' },
        ],
      },
      createsFileTypes: ['oddeck'],
      createDocument: async (request) => {
        created.push(`${request.name}.${request.fileType}`);
        return { type: 'document', id: 'doc-1', title: request.name };
      },
    });
    const bytes = new Uint8Array([60]);
    const create = (fileType: string, name = ' Deck ') =>
      host.documents!.create({ name, fileType, bytes });

    await expect(create('oddeck')).rejects.toMatchObject(denied);
    grants.push('documents.write');
    await expect(create('md')).rejects.toMatchObject({ code: 'invalid_input' });
    await expect(create('oddeck', '  ')).rejects.toMatchObject({
      code: 'invalid_input',
    });
    await expect(create('oddeck')).resolves.toEqual({
      type: 'document',
      id: 'doc-1',
      title: 'Deck',
    });
    expect(created).toEqual(['Deck.oddeck']);
    // Without a creating provider there is no Host.documents at all.
    expect(createPackageHost(input).documents).toBeUndefined();
  });

  it('rechecks session write policy on the standalone card answer endpoint', async () => {
    const rights = new Set<Capability>();
    const { host, requests, input } = fixture();
    const send = () =>
      postBrokeredCardAnswer(
        {
          context: host.context,
          packagePolicy: () => rights,
          declared: new Set(['sessions.write']),
          granted: () => new Set(['sessions.write']),
        },
        input.transport,
        { sessionId: 'session', actionId: 'action', prompt: 'answer' }
      );
    await expect(send()).rejects.toMatchObject(denied);
    expect(requests).toHaveLength(0);
    rights.add('sessions.write');
    await send();
    expect(requests).toHaveLength(1);
  });

  it('checks both rights for forking and linking, including the direct harness route', async () => {
    const rights = new Set<Capability>(['sessions.start', 'tasks.write']);
    const { host, requests } = fixture(() => rights);
    const fork = () =>
      host.data.sessions.fork({ sourceSessionId: 'source', teamId: 'team' });
    const link = () =>
      host.data.sessions.setTask({ sessionId: 'session', taskId: 'task' });
    await expect(fork()).rejects.toMatchObject(denied);
    await expect(link()).rejects.toMatchObject(denied);
    expect(requests).toHaveLength(0);
    rights.add('sessions.read');
    rights.add('sessions.link');
    await fork();
    await link();
    expect(requests.map((r) => r.service)).toEqual([
      'extensions',
      'agent-harness',
    ]);
  });

  it('narrows a shared read grant to selected methods and applies revocation immediately', async () => {
    const profile = {
      capabilities: ['sessions.read', 'sessions.start'],
      methods: ['sessions.get'],
      additionalMethods: ['sessions.list', 'sessions.fork'],
    };
    const { host, requests } = fixture(() => profile);
    expect(host.permissions.has('sessions.read')).toBe(true);
    expect(host.permissions.has('sessions.start')).toBe(false);
    await host.data.sessions.get('session');
    await expect(host.data.sessions.list()).rejects.toMatchObject(denied);
    await expect(
      host.data.sessions.fork({ sourceSessionId: 'source', teamId: 'team' })
    ).rejects.toMatchObject(denied);
    profile.methods.length = 0;
    expect(host.permissions.has('sessions.read')).toBe(false);
    await expect(host.data.sessions.get('session')).rejects.toMatchObject(
      denied
    );
    expect(requests).toHaveLength(1);
  });

  it('refuses local and UI rights injected into a data method profile', async () => {
    const { host, requests } = fixture(() => ({
      methods: ['sessions.get'],
      capabilities: [
        'sessions.read',
        'storage.read',
        'storage.write',
        'settings.write',
        'ui.split',
      ],
      has: () => true,
    }));
    await expect(host.data.sessions.get('session')).rejects.toMatchObject(
      denied
    );
    await expect(host.storage.get('draft')).rejects.toMatchObject(denied);
    await expect(host.storage.set('draft', true)).rejects.toMatchObject(denied);
    await expect(host.settings.set('flag', true)).rejects.toMatchObject(denied);
    await expect(
      host.ui.openBeside(
        { type: 'task', id: 'a', title: 'A' },
        { type: 'task', id: 'b', title: 'B' }
      )
    ).rejects.toMatchObject(denied);
    expect(host.permissions.has('ui.split')).toBe(false);
    expect(requests).toHaveLength(0);
  });

  it('never extends a selected session write method to the standalone card endpoint', async () => {
    const profile = {
      capabilities: ['sessions.write'],
      methods: ['sessions.submit', 'sessions.rename'],
    };
    const { host, requests, input } = fixture();
    await expect(
      postBrokeredCardAnswer(
        {
          context: host.context,
          packagePolicy: () => profile,
          declared: new Set(['sessions.write']),
          granted: () => new Set(['sessions.write']),
        },
        input.transport,
        { sessionId: 'session', actionId: 'action', prompt: 'answer' }
      )
    ).rejects.toMatchObject(denied);
    expect(requests).toHaveLength(0);
  });

  it('requires both fork rights in one policy lookup and in live grants', async () => {
    const methods = ['sessions.fork'];
    const snapshots = [
      ['sessions.start'],
      ['sessions.read'],
      ['sessions.start', 'sessions.read'],
    ];
    const { host, requests, grants } = fixture(() => {
      const capabilities = snapshots.shift();
      return capabilities && { methods, capabilities };
    });
    const fork = () =>
      host.data.sessions.fork({ sourceSessionId: 'source', teamId: 'team' });
    await expect(fork()).rejects.toMatchObject(denied);
    await expect(fork()).rejects.toMatchObject(denied);
    await fork();
    snapshots.push(['sessions.start', 'sessions.read']);
    grants.splice(grants.indexOf('sessions.read'), 1);
    await expect(fork()).rejects.toMatchObject(denied);
    expect(requests).toHaveLength(1);
  });

  it('enforces the selected method and both rights on direct task links', async () => {
    const capabilities = ['tasks.write', 'sessions.link'];
    const methods = ['sessions.setTask'];
    const snapshots = [
      { capabilities, methods: ['tasks.update'] },
      { capabilities, methods: ['tasks.update'] },
      { capabilities: ['tasks.write'], methods },
      { capabilities: ['sessions.link'], methods },
      { capabilities, methods },
      { capabilities, methods },
    ];
    const { host, requests } = fixture(() => snapshots.shift());
    const link = () =>
      host.data.sessions.setTask({ sessionId: 'session', taskId: 'task' });
    expect(host.permissions.has('sessions.link')).toBe(false);
    await expect(link()).rejects.toMatchObject(denied);
    await expect(link()).rejects.toMatchObject({
      ...denied,
      capability: 'sessions.link',
    });
    await expect(link()).rejects.toMatchObject({
      ...denied,
      capability: 'tasks.write',
    });
    expect(host.permissions.has('sessions.link')).toBe(true);
    await link();
    expect(requests.map((r) => r.service)).toEqual(['agent-harness']);
  });

  it('rejects malformed method profiles and deactivation during lookup', async () => {
    const profile = {
      capabilities: ['sessions.read'],
      methods: ['sessions.get'],
    };
    const { host, requests, controller } = fixture(() => profile);
    const get = () => host.data.sessions.get('session');
    Reflect.deleteProperty(profile, 'methods');
    await expect(get()).rejects.toMatchObject(denied);
    Reflect.set(profile, 'methods', 'sessions.get');
    await expect(get()).rejects.toMatchObject(denied);
    profile.methods = ['sessions.get'];
    Reflect.set(profile, 'capabilities', ['sessions.read', null]);
    await expect(get()).rejects.toMatchObject(denied);
    profile.capabilities = ['sessions.read'];
    Object.defineProperty(profile, 'methods', {
      get() {
        controller.abort();
        return ['sessions.get'];
      },
    });
    await expect(get()).rejects.toMatchObject({ code: 'deactivated' });
    expect(requests).toHaveLength(0);
  });

  it('keeps the existing grants and local storage behavior without a policy', async () => {
    const { host, requests, grants } = fixture();
    expect(Object.isFrozen(host.context)).toBe(true);
    expect(Reflect.set(host.context, 'profileId', 'profile-b')).toBe(false);
    grants.splice(0, grants.length, 'tasks.write');
    await host.data.sessions.setTask({ sessionId: 'session', taskId: 'task' });
    await host.storage.delete('draft');
    expect(requests).toHaveLength(2);
  });
});

it('replaces activation and policy on reinstall without an intervening empty set', async () => {
  const enablement = createFakeEnablement(
    profileSet('profile-a', [CONTROL_ENABLED])
  );
  const { entries } = controlEntries(createControlSpies());
  const requests: BrokerRequest[] = [];
  const { host, dispose } = createRoot((dispose) => ({
    dispose,
    host: createExtensionHost({
      enablement: enablement.source,
      entries,
      manifests: [CONTROL_MANIFEST],
      platform: 'web',
      commands: createFakeCommands().sink,
      translate: (_, key) => key,
      packagePolicy: ({ installId }) =>
        installId === CONTROL_ENABLED.installId
          ? new Set(['tasks.read', 'tasks.write', 'storage.read'])
          : new Set(['storage.read']),
      transport: {
        send: async (request) => {
          requests.push(request);
          return { status: 200, body: { value: true } };
        },
      },
    }),
  }));
  try {
    const enabled = () =>
      vi.waitFor(() => expect(host.health(CONTROL_ID)?.state).toBe('enabled'));
    await enabled();
    await host.ensureActive(CONTROL_ID, 'onEnabled');
    const previous = host.packageHost(CONTROL_ID);
    if (!previous) throw new Error('missing first activation');
    await previous.data.tasks.get('task');
    enablement.setEffectiveSet(
      profileSet('profile-a', [
        {
          ...CONTROL_ENABLED,
          installId: 'install-b',
          grantedCapabilities: ['tasks.read', 'tasks.write'],
        },
      ])
    );
    await enabled();
    await expect(previous.storage.get('draft')).rejects.toMatchObject({
      code: 'deactivated',
    });
    expect(previous.permissions.has('tasks.write')).toBe(false);
    await host.ensureActive(CONTROL_ID, 'onEnabled');
    const current = host.packageHost(CONTROL_ID);
    if (!current) throw new Error('missing second activation');
    expect(current.context.installId).toBe('install-b');
    await expect(current.data.tasks.get('task')).rejects.toMatchObject({
      code: 'permission_denied',
    });
    await current.storage.get('draft');
    expect(requests).toHaveLength(2);
    expect(requests[1]?.path).toContain('install=install-b');
  } finally {
    await host.dispose();
    dispose();
  }
});
