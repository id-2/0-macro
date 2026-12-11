// Web tests for `rox.computer-control` (D24): acceptance, negative, cleanup, previous release.

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { fireEvent, render } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import module, { webListenerCount } from './index';
import {
  clearAllProfileData,
  filterPickableWindows,
  REVOCATION_GEN_KEY,
} from './model';
import prevModule from './previous/index';
import rawPrevManifest from './previous/rox-extension.json';
import rawManifest from './rox-extension.json';
import { WindowRequestCard } from './views';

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
  it('success: picker shows only ordinary windows and submits chosen window once', async () => {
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
          windows: [
            { id: 'W1', owner: 'com.example.notes', title: 'Notes' },
            { id: 'W3', owner: 'rox-process-tree', title: 'Rox Passwords' },
            { id: 'W4', owner: 'com.apple.SecurityAgent', title: 'Auth' },
            { id: 'W9', owner: 'com.1password.1password', title: '1Password' },
          ],
        },
      })
    );

    expect(view.container.textContent).toContain('Notes');
    expect(view.container.textContent).not.toContain('Rox Passwords');
    expect(view.container.textContent).not.toContain('1Password');

    const radio = view.container.querySelector(
      'input[value="W1"]'
    ) as HTMLInputElement;
    await fireEvent.change(radio);
    const btn = view.container.querySelector('button') as HTMLButtonElement;
    await fireEvent.click(btn);
    await fireEvent.click(btn);
    expect(submit).toHaveBeenCalledTimes(1);
    expect(submit).toHaveBeenCalledWith({ windowId: 'W1', leaseMinutes: 15 });
    view.unmount();
  });

  it('negative: protected surfaces (Passwords, login, consent, org extra) are excluded', () => {
    const filtered = filterPickableWindows(
      [
        { id: 'W1', owner: 'com.example.notes', title: 'Notes' },
        { id: 'W3', owner: 'rox-process-tree', title: 'Rox Consent' },
        { id: 'W7', owner: 'com.apple.loginwindow', title: 'Login' },
        { id: 'W8', owner: 'SystemSettings.exe', title: 'Settings' },
        { id: 'W10', owner: 'com.corp.vault', title: 'Corp Vault' },
      ],
      ['com.corp.vault']
    );
    expect(filtered.map((w) => w.id)).toEqual(['W1']);
  });

  it('cleanup: stop command revokes, disable leaves 0 registrations and 0 listeners, diagnose works, delete-data clears storage', async () => {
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

    // Diagnose reports healthy when permissions present, problem when revoked.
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

    // delete-data cleanup removes package storage keys.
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

    // Previous version 0.1.0 activates and deactivates cleanly for rollback.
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
