import { describe, expect, it } from 'bun:test';
import { createRoot, createSignal } from 'solid-js';
import type { ExtensionManifest, Host } from '../src/index';
import { createTestHost, runConformanceSuite } from '../src/testing';
import {
  Button,
  Card,
  getExtensionUiKit,
  isExtensionUiKitRegistered,
  registerExtensionUiKit,
  resetExtensionUiKit,
  useHostData,
  useHostSetting,
  useHostStorage,
  useHostTranslate,
  useTargetObject,
} from '../src/ui';

const BASE_MANIFEST: ExtensionManifest = {
  manifestVersion: '0.1',
  id: 'rox.sdk-conformance-fixture',
  publisher: { id: 'rox', name: 'Rox' },
  version: '0.2.0',
  display: {
    nameKey: 'name',
    summaryKey: 'summary',
    descriptionKey: 'description',
  },
  compatibility: {
    rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
    sdk: { min: '0.2.0', below: '0.3.0' },
  },
  platforms: ['web', 'desktop'],
  locales: { namespace: 'extSdkFixture', supported: ['en', 'ru'] },
  execution: { kind: 'bundled', web: true, server: true },
  contributions: [
    {
      kind: 'command',
      id: 'ping',
      titleKey: 'ping',
      handler: 'ping',
    },
    {
      kind: 'agentSkill',
      id: 'demo-skill',
      name: 'demo-skill',
      titleKey: 'skill',
      descriptionKey: 'skill_desc',
      skillFile: 'skills/demo/SKILL.md',
    } as never,
    {
      kind: 'agentInstructions',
      id: 'demo-instructions',
      titleKey: 'inst',
      instructionsFile: 'AGENTS.md',
    } as never,
    {
      kind: 'mcpServer',
      id: 'demo-mcp',
      titleKey: 'mcp',
      transport: 'stdio',
      command: 'demo-mcp',
    } as never,
  ],
  permissions: [],
  settings: [
    {
      type: 'string',
      key: 'greeting',
      labelKey: 'greeting',
      maxLength: 200,
      default: 'hello',
    },
  ],
  license: 'MIT',
  source: { kind: 'original' },
};

describe('testing.ts registration counts regression', () => {
  it('tracks agentSkill, agentInstructions, and mcpServer without NaN', async () => {
    const testHost = createTestHost({
      manifest: BASE_MANIFEST,
      module: { handlers: { ping: () => {} } },
    });
    await testHost.activate();
    const active = testHost.registrations();
    expect(active.command).toBe(1);
    expect(active.agentSkill).toBe(1);
    expect(active.agentInstructions).toBe(1);
    expect(active.mcpServer).toBe(1);
    for (const value of Object.values(active)) {
      expect(Number.isNaN(value)).toBe(false);
    }

    await testHost.deactivate();
    const after = testHost.registrations();
    expect(after.agentSkill).toBe(0);
    expect(after.agentInstructions).toBe(0);
    expect(after.mcpServer).toBe(0);
  });
});

describe('runConformanceSuite', () => {
  it('passes for a valid manifest, matching en/ru locales, and clean lifecycle', async () => {
    const report = await runConformanceSuite({
      manifest: BASE_MANIFEST,
      module: { handlers: { ping: () => {} } },
      locales: {
        en: { name: 'Fixture', ping: 'Ping' },
        ru: { name: 'Фикстура', ping: 'Пинг' },
      },
    });
    expect(report.passed).toBe(true);
    expect(report.checks.every((check) => check.passed)).toBe(true);
  });

  it('reports locale-parity failure when ru keys diverge from en', async () => {
    const report = await runConformanceSuite({
      manifest: BASE_MANIFEST,
      module: { handlers: { ping: () => {} } },
      locales: {
        en: { name: 'Fixture', ping: 'Ping' },
        ru: { name: 'Фикстура' },
      },
    });
    expect(report.passed).toBe(false);
    const parity = report.checks.find(
      (check) => check.name === 'locale-parity'
    );
    expect(parity?.passed).toBe(false);
    expect(parity?.detail).toContain('ru.ping');
  });

  it('reports lifecycle errors without crashing caller unless throwOnFailure is set', async () => {
    const report = await runConformanceSuite({
      manifest: BASE_MANIFEST,
      module: {
        handlers: { ping: () => {} },
        activate() {
          throw new Error('boom');
        },
      },
    });
    expect(report.passed).toBe(false);
    expect(
      report.checks.find((check) => check.name === 'no-unhandled-throws')
        ?.passed
    ).toBe(false);
  });
});

describe('@rox-one/extension-sdk/ui registry and hooks', () => {
  it('returns safe fallbacks when unregistered and delegates after registration', () => {
    resetExtensionUiKit();
    expect(isExtensionUiKitRegistered()).toBe(false);
    expect(Card({ children: 'fallback-body' })).toBe('fallback-body');
    expect(Button({ children: 'ok' })).toBe('ok');

    const fallback = getExtensionUiKit();
    const customButton = Object.assign(
      (props: { children?: string }) => `custom:${props.children ?? ''}`,
      { displayName: 'CustomButton' }
    );
    registerExtensionUiKit({
      ...fallback,
      Button: customButton,
    });
    expect(isExtensionUiKitRegistered()).toBe(true);
    expect(Button({ children: 'save' })).toBe('custom:save');
    expect(Button.displayName).toBe('CustomButton');
    resetExtensionUiKit();
  });

  it('supports SolidJS host hooks with reactive updates and cleanup', async () => {
    const controller = new AbortController();
    const fakeHost: Host = {
      context: {
        packageId: BASE_MANIFEST.id,
        version: BASE_MANIFEST.version,
        profileId: 'p1',
        installId: 'i1',
        locale: 'en',
        signal: controller.signal,
      },
      ui: {
        open: async () => {},
        openBeside: async () => {},
        toast: () => {},
        t: (key: string) => `ns.${key}`,
      },
      data: {} as Host['data'],
      storage: {
        get: async <T>() => ({
          value: { count: 7 } as T,
          revision: 2,
        }),
        set: async () => ({ revision: 3 }),
        delete: async () => {},
        list: async () => [],
      },
      permissions: { has: () => true, onChange: () => () => {} },
      settings: {
        get: <T>() => 'hi' as T,
        set: async () => {},
        onChange: () => () => {},
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
    };

    await new Promise<void>((resolve, reject) => {
      createRoot((dispose) => {
        const run = async () => {
          const [target, setTarget] = createSignal<
            { type: 'task'; id: string; title: string } | undefined
          >({ type: 'task', id: 't1', title: 'Task 1' });
          const targetState = useTargetObject(target);
          expect(targetState.present()).toBe(true);
          expect(targetState.id()).toBe('t1');
          setTarget(undefined);
          expect(targetState.present()).toBe(false);

          const translate = useHostTranslate(fakeHost);
          expect(translate('hello')).toBe('ns.hello');

          const setting = useHostSetting<string>(
            fakeHost,
            'greeting',
            'fallback'
          );
          expect(setting.value()).toBe('hi');

          const storage = useHostStorage<{ count: number }>(fakeHost, 'state');
          const data = useHostData(fakeHost, async (_h, signal) => {
            expect(signal.aborted).toBe(false);
            return 42;
          });

          // Under bun's default server export condition, createEffect does not
          // auto-run; invoking reload/refetch exercises the exact async path
          // in both SSR and browser runs.
          await storage.reload();
          await data.refetch();
          expect(storage.value()).toEqual({ count: 7 });
          expect(storage.revision()).toBe(2);
          expect(data.data()).toBe(42);
        };
        run()
          .then(() => {
            dispose();
            controller.abort();
            resolve();
          })
          .catch((error) => {
            dispose();
            controller.abort();
            reject(error);
          });
      });
    });
  });
});
