// Web tests for `rox.computer-control` (D24): acceptance, negative, cleanup, previous release.

import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import module, { webListenerCount } from './index';
import {
  AUDIT_STORAGE_KEY,
  classifyWindowProtection,
  clearAllProfileData,
  filterPickableWindows,
  REVOCATION_GEN_KEY,
  safeWindowSnapshotSrc,
} from './model';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { SettingsPage, WindowRequestCard } from './views';

function installTestUiKit(): void {
  const base = getExtensionUiKit();
  const Box = (props: Record<string, unknown>) => (
    <div
      class={props.class as string | undefined}
      data-testid={props['data-testid'] as string | undefined}
      aria-label={props['aria-label'] as string | undefined}
    >
      {props.children as never}
    </div>
  );
  const CardComp = Object.assign(Box, {
    Header: Box,
    Media: Box,
    Body: Box,
    Footer: Box,
    Title: Box,
    Description: Box,
    Metadata: Box,
    Actions: Box,
  });
  const PanelComp = Object.assign(Box, {
    Header: Box,
    Toolbar: Box,
    Body: Box,
    Footer: Box,
  });
  const kit: ExtensionUiKit = {
    ...base,
    Card: CardComp,
    Panel: PanelComp,
    Surface: Box,
    Badge: (props: Record<string, unknown>) => (
      <span
        data-slot="badge"
        data-variant={props.variant as string | undefined}
        data-testid={props['data-testid'] as string | undefined}
        class={props.class as string | undefined}
      >
        {props.children as never}
      </span>
    ),
    Button: (props: Record<string, unknown>) => (
      <button
        type="button"
        disabled={Boolean(props.disabled)}
        aria-pressed={props['aria-pressed'] as boolean | undefined}
        data-testid={props['data-testid'] as string | undefined}
        class={props.class as string | undefined}
        onClick={props.onClick as (() => void) | undefined}
      >
        {props.children as never}
      </button>
    ),
    Input: (props: Record<string, unknown>) => (
      <input
        type="text"
        value={String(props.value ?? '')}
        placeholder={props.placeholder as string | undefined}
        disabled={Boolean(props.disabled)}
        aria-label={props['aria-label'] as string | undefined}
        data-testid={props['data-testid'] as string | undefined}
        onInput={props.onInput as ((e: Event) => void) | undefined}
      />
    ),
    EmptyStatePanel: (props: Record<string, unknown>) => (
      <div
        role="status"
        data-testid={props['data-testid'] as string | undefined}
      >
        {props.title as string | undefined}
      </div>
    ),
  };
  registerExtensionUiKit(kit);
}

const manifest = rawManifest as unknown as ExtensionManifest;
const prevManifest = rawPrevManifest as unknown as ExtensionManifest;

const webOnly = (m: ExtensionManifest): ExtensionManifest => ({
  ...m,
  contributions: m.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
});

describe('rox.computer-control web', () => {
  beforeEach(() => {
    installTestUiKit();
  });

  afterEach(() => {
    resetExtensionUiKit();
  });

  it('success: picker shows allowlisted windows, hard-deny badges, preview, audit log, and submits once', async () => {
    const submit = vi.fn(async () => {});
    const host = {
      settings: { get: (k: string) => (k === 'lease-minutes' ? 15 : '') },
      ui: { t: (k: string) => k },
    } as never;

    const view = render(() =>
      WindowRequestCard({
        host,
        callId: 'c-1',
        submit,
        result: {
          mode: 'real-runtime',
          windows: [
            { id: 'W1', owner: 'com.example.notes', title: 'Notes' },
            { id: 'W3', owner: 'rox-process-tree', title: 'Rox Passwords' },
            { id: 'W4', owner: 'com.apple.SecurityAgent', title: 'Auth' },
            { id: 'W9', owner: 'com.1password.1password', title: '1Password' },
          ],
          capture: {
            width: 800,
            height: 600,
            mime: 'image/png',
            dataBase64: 'iVBORw0KGgo=',
          },
          auditLog: [
            {
              operationId: 'op-1',
              action: 'window.list',
              outcome: 'allowed',
              detailCode: 'ok',
            },
          ],
        },
      })
    );

    expect(view.container.textContent).toContain('Notes');
    expect(view.container.textContent).not.toContain('Rox Passwords');
    expect(view.container.textContent).not.toContain('1Password');
    expect(view.getByTestId('hard-deny-badges')).toBeTruthy();
    expect(view.getByTestId('deny-badge-passwords')).toBeTruthy();
    expect(view.getByTestId('deny-badge-login')).toBeTruthy();
    expect(view.getByTestId('deny-badge-consent')).toBeTruthy();
    expect(view.getByTestId('cua-preview-img').getAttribute('src')).toContain(
      'data:image/png;base64,'
    );
    expect(view.getByTestId('cua-audit-log').textContent).toContain('op-1');
    expect(view.getByTestId('cua-mode-badge').textContent).toBe(
      'badge_mode_real'
    );

    await fireEvent.click(view.getByTestId('cua-win-W1'));
    const grantBtn = view.getByTestId('btn-grant-window');
    await fireEvent.click(grantBtn);
    await fireEvent.click(grantBtn);
    expect(submit).toHaveBeenCalledTimes(1);
    expect(submit).toHaveBeenCalledWith({ windowId: 'W1', leaseMinutes: 15 });
    view.unmount();
  });

  it('negative: protected surfaces are excluded and settings refuses allowlisting denied apps', async () => {
    const filtered = filterPickableWindows(
      [
        { id: 'W1', owner: 'com.example.notes', title: 'Notes' },
        { id: 'W3', owner: 'rox-process-tree', title: 'Rox Consent' },
        { id: 'W7', owner: 'com.apple.loginwindow', title: 'Login' },
        { id: 'W8', owner: 'SystemSettings.exe', title: 'Settings' },
        { id: 'W10', owner: 'com.corp.vault', title: 'Corp Vault' },
        { id: 'W11', owner: 'com.example.app', title: 'Keychain Access' },
      ],
      ['com.corp.vault']
    );
    expect(filtered.map((w) => w.id)).toEqual(['W1']);

    const allowlisted = filterPickableWindows(
      [
        { id: 'W1', owner: 'com.example.notes', title: 'Notes' },
        { id: 'W2', owner: 'com.example.mail', title: 'Mail' },
      ],
      [],
      ['com.example.notes']
    );
    expect(allowlisted.map((w) => w.id)).toEqual(['W1']);

    expect(
      classifyWindowProtection({
        id: 'W12',
        owner: 'com.apple.Notes',
        title: 'Extension Consent',
      }).allowed
    ).toBe(false);

    expect(
      safeWindowSnapshotSrc({
        width: 1600,
        height: 900,
        mime: 'image/png',
        dataBase64: 'AQID',
      })
    ).toBeUndefined();
    expect(
      safeWindowSnapshotSrc({
        width: 800,
        height: 600,
        mime: 'image/svg+xml',
        dataBase64: 'PHN2Zz4=',
      })
    ).toBeUndefined();

    const store = new Map<string, unknown>([
      [
        AUDIT_STORAGE_KEY,
        [
          {
            operationId: 'op-a1',
            action: 'capture',
            outcome: 'denied',
            detailCode: 'PROTECTED_SURFACE',
          },
        ],
      ],
    ]);
    const host = {
      context: { signal: new AbortController().signal },
      permissions: { has: () => true },
      settings: { get: () => '' },
      storage: {
        get: async (k: string) =>
          store.has(k) ? { value: store.get(k), revision: 1 } : undefined,
        set: async (k: string, v: unknown) => {
          store.set(k, v);
          return { revision: 2 };
        },
        delete: async (k: string) => {
          store.delete(k);
        },
        list: async () => [...store.keys()],
      },
      log: { info: () => {}, warn: () => {}, error: () => {} },
      ui: { t: (k: string) => k, toast: () => {} },
    } as never;

    const settingsView = render(() => SettingsPage({ host }));
    const input = settingsView.getByTestId(
      'cua-allowlist-input'
    ) as HTMLInputElement;
    fireEvent.input(input, { target: { value: 'com.1password.1password' } });
    fireEvent.click(settingsView.getByTestId('btn-add-allowlist'));
    expect(await settingsView.findByTestId('cua-allowlist-error')).toBeTruthy();
    await waitFor(() => {
      expect(settingsView.getByTestId('cua-audit-log').textContent).toContain(
        'op-a1'
      );
    });
    fireEvent.input(input, { target: { value: 'com.example.notes' } });
    fireEvent.click(settingsView.getByTestId('btn-add-allowlist'));
    await waitFor(() => {
      expect(
        settingsView.getByTestId('cua-allowlist-items').textContent
      ).toContain('com.example.notes');
    });
    settingsView.unmount();
  });

  it('cleanup: stop command revokes, disable leaves 0 registrations and 0 listeners, diagnose works, delete-data clears storage', async () => {
    expect(manifest.manifestVersion).toBe('0.2');
    expect(manifest.version).toBe('0.1.3');

    const th = createTestHost({
      manifest: webOnly(manifest),
      module,
      granted: ['computer.control', 'sessions.read'],
    });
    await th.activate();
    expect(th.registrations()).toMatchObject({
      settingsPage: 1,
      chatCard: 1,
      command: 1,
      eventHandler: 1,
    });
    expect(webListenerCount()).toBe(1);

    await th.runCommand('stop');
    expect(th.storageSnapshot()[REVOCATION_GEN_KEY]).toBe(2);

    expect(
      await module.diagnose?.({ permissions: { has: () => true } } as never)
    ).toEqual([]);
    expect(
      await module.diagnose?.({
        permissions: { has: (c: string) => c !== 'computer.control' },
      } as never)
    ).toEqual([
      { code: 'permission_revoked', messageKey: 'error_lease_revoked' },
    ]);

    await th.deactivate();
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);
    expect(webListenerCount()).toBe(0);

    const store = new Map<string, unknown>([[REVOCATION_GEN_KEY, 3]]);
    await clearAllProfileData({
      storage: {
        list: async () => [...store.keys()],
        delete: async (k: string) => {
          store.delete(k);
        },
      },
    } as never);
    expect(store.size).toBe(0);

    const prevHost = createTestHost({
      manifest: webOnly(prevManifest),
      module: prevModule,
      granted: ['computer.control', 'sessions.read'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().command).toBe(1);
    await prevHost.deactivate();
    expect(Object.values(prevHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
  });
});
