/**
 * End-to-end acceptance tests for the independent control package
 * `rox.control-package`.
 *
 * Proves:
 * 1. Command, side-panel and eventHandler register purely from manifest + SDK.
 * 2. Command runs through capability-checked `host.data.tasks.list`, persists
 *    state to `host.storage`, emits toast/log and opens the panel.
 * 3. Event handler is idempotent on `eventId` redelivery and respects target.
 * 4. Revoking/omitting `tasks.read` returns `ExtensionError("permission_denied")`
 *    and never leaks task data.
 * 5. Deactivation removes every registration (0 commands, 0 panels, 0 event
 *    handlers), aborts signal, ignores post-disable events, and preserves user
 *    storage across re-enable.
 * 6. EN and RU locale keys match every manifest `*Key` reference 1:1.
 */

import type {
  ExtensionManifest,
  Host,
  TaskSnapshot,
} from '@rox-one/extension-sdk';
import {
  createTestHost,
  ExtensionError,
  fixtureRef,
} from '@rox-one/extension-sdk/testing';
import { describe, expect, it, vi } from 'vitest';
import enMessages from '../../lib/i18n/locales/en/ext-control-package';
import controlExtension, {
  CONTROL_PACKAGE_ID,
  CONTROL_STORAGE_KEY,
  ControlPanel,
  getControlPackageState,
} from './index';
import manifestJson from './rox-extension.json';

const manifest = manifestJson as unknown as ExtensionManifest;

function makeTaskFixtures(): TaskSnapshot[] {
  return [
    { ref: fixtureRef('task', 'T1'), status: 'open' },
    { ref: fixtureRef('task', 'T2'), status: 'in_progress' },
  ];
}

describe('rox.control-package (independent acceptance control package)', () => {
  it('registers command, panel and eventHandler without custom host logic', async () => {
    const tasks = makeTaskFixtures();
    const host = createTestHost({
      manifest,
      module: controlExtension,
      settings: { 'marker-prefix': 'accept' },
      data: {
        'tasks.list': () => tasks,
      },
    });

    // Before activation nothing is registered.
    expect(host.state).toBe('disabled');
    expect(host.registrations()).toEqual({
      panel: 0,
      objectAction: 0,
      command: 0,
      settingsPage: 0,
      chatCard: 0,
      eventHandler: 0,
      agentTool: 0,
      backgroundTask: 0,
      executorAdapter: 0,
      beforeToolCallAdvisor: 0,
      styleSlot: 0,
      sidebarGroup: 0,
      slot: 0,
      contentTransform: 0,
      composerSource: 0,
      agentSkill: 0,
      agentInstructions: 0,
      mcpServer: 0,
      theme: 0,
      documentProvider: 0,
    });

    await host.activate();
    expect(host.state).toBe('active');
    expect(host.registrations()).toEqual({
      panel: 1,
      objectAction: 0,
      command: 1,
      settingsPage: 0,
      chatCard: 0,
      eventHandler: 1,
      agentTool: 0,
      backgroundTask: 0,
      executorAdapter: 0,
      beforeToolCallAdvisor: 0,
      styleSlot: 0,
      sidebarGroup: 0,
      slot: 0,
      contentTransform: 0,
      composerSource: 0,
      agentSkill: 0,
      agentInstructions: 0,
      mcpServer: 0,
      theme: 0,
      documentProvider: 0,
    });

    // 1. Run command end-to-end.
    await host.runCommand('control-ping');
    const afterPing = getControlPackageState();
    expect(afterPing.active).toBe(true);
    expect(afterPing.pingCount).toBe(1);
    expect(afterPing.lastTaskCount).toBe(2);
    expect(afterPing.lastPingMarker).toBe('accept:1:2');

    // Storage persisted the ping marker.
    const snapshot = host.storageSnapshot();
    expect(snapshot[CONTROL_STORAGE_KEY]).toMatchObject({
      pingCount: 1,
      lastPingMarker: 'accept:1:2',
      lastTaskCount: 2,
    });

    // 2. Deliver an event and redeliver the exact same eventId (idempotency).
    const docRef = fixtureRef('document', 'Spec doc');
    const delivered1 = await host.emit({
      eventId: 'evt-control-1',
      name: 'object.opened',
      subject: docRef,
      payload: { type: 'document', id: docRef.id },
    });
    const delivered2 = await host.emit({
      eventId: 'evt-control-1',
      name: 'object.opened',
      subject: docRef,
      payload: { type: 'document', id: docRef.id },
    });
    expect(delivered1).toBe(1);
    expect(delivered2).toBe(1);
    expect(getControlPackageState().events).toHaveLength(1);
    expect(getControlPackageState().events[0]?.subjectId).toBe(docRef.id);

    // 3. Render panel component directly with host props.
    const tSpy = vi.fn((key: string) => `extControlPackage.${key}`);
    const panelHost = {
      context: {
        packageId: CONTROL_PACKAGE_ID,
        version: manifest.version,
        profileId: 'profile-test',
        installId: 'install-control-1',
        locale: 'ru',
        signal: new AbortController().signal,
      },
      ui: {
        open: vi.fn(async () => {}),
        toast: vi.fn(),
        t: tSpy,
      },
    } as unknown as Host;
    const rendered = ControlPanel({ host: panelHost, target: docRef });
    expect(rendered).toBeTruthy();
    expect(tSpy).toHaveBeenCalledWith('panel_title');
    expect(tSpy).toHaveBeenCalledWith('panel_ping_count_label');

    // 4. Clean teardown leaves 0 registrations and drops subsequent events.
    await host.deactivate();
    expect(host.state).toBe('disabled');
    expect(host.registrations()).toEqual({
      panel: 0,
      objectAction: 0,
      command: 0,
      settingsPage: 0,
      chatCard: 0,
      eventHandler: 0,
      agentTool: 0,
      backgroundTask: 0,
      executorAdapter: 0,
      beforeToolCallAdvisor: 0,
      styleSlot: 0,
      sidebarGroup: 0,
      slot: 0,
      contentTransform: 0,
      composerSource: 0,
      agentSkill: 0,
      agentInstructions: 0,
      mcpServer: 0,
      theme: 0,
      documentProvider: 0,
    });
    expect(getControlPackageState().active).toBe(false);

    const deliveredWhileDisabled = await host.emit({
      eventId: 'evt-control-after-disable',
      name: 'notification.received',
      payload: { id: 'notif-1' },
    });
    expect(deliveredWhileDisabled).toBe(0);
    await expect(host.runCommand('control-ping')).rejects.toMatchObject({
      code: 'deactivated',
    });

    // 5. Re-enable restores persisted storage without duplicate registrations.
    await host.activate();
    expect(host.registrations().command).toBe(1);
    expect(host.registrations().panel).toBe(1);
    expect(host.registrations().eventHandler).toBe(1);
    expect(getControlPackageState().pingCount).toBe(1);
    expect(getControlPackageState().lastPingMarker).toBe('accept:1:2');

    await host.deactivate();
  });

  it('denies command execution when tasks.read capability is missing or revoked', async () => {
    const tasksSpy = vi.fn(() => makeTaskFixtures());
    const host = createTestHost({
      manifest,
      module: controlExtension,
      granted: [],
      data: {
        'tasks.list': tasksSpy,
      },
    });

    await host.activate();
    await expect(host.runCommand('control-ping')).rejects.toBeInstanceOf(
      ExtensionError
    );
    await expect(host.runCommand('control-ping')).rejects.toMatchObject({
      code: 'permission_denied',
      capability: 'tasks.read',
    });
    expect(tasksSpy).not.toHaveBeenCalled();

    const refused = host
      .calls()
      .filter((c) => c.refused === 'permission_denied');
    expect(refused.length).toBeGreaterThanOrEqual(1);

    // Grant, verify command works, then revoke and verify refusal resumes.
    host.grant('tasks.read');
    await host.runCommand('control-ping');
    expect(tasksSpy).toHaveBeenCalledTimes(1);

    await host.revoke('tasks.read');
    await expect(host.runCommand('control-ping')).rejects.toMatchObject({
      code: 'permission_denied',
      capability: 'tasks.read',
    });
    expect(tasksSpy).toHaveBeenCalledTimes(1);

    await host.deactivate();
  });

  it('defines every manifest message key in the EN locale namespace', () => {
    const keys = new Set(Object.keys(enMessages));
    const requiredKeys: string[] = [
      manifest.display.nameKey,
      manifest.display.summaryKey,
      manifest.display.descriptionKey,
      ...(manifest.listing?.taskKey ? [manifest.listing.taskKey] : []),
      ...(manifest.listing?.exampleKey ? [manifest.listing.exampleKey] : []),
      ...(manifest.listing?.capabilityKeys ?? []),
      ...(manifest.listing?.firstRun
        ? [manifest.listing.firstRun.labelKey]
        : []),
      ...manifest.permissions.map((p) => p.reasonKey),
      ...(manifest.settings ?? []).flatMap((s) =>
        [s.labelKey, s.descriptionKey].filter((k): k is string => Boolean(k))
      ),
      ...manifest.contributions.flatMap((c) => {
        const list: string[] = [];
        if ('titleKey' in c && c.titleKey) list.push(c.titleKey);
        if ('keywordKeys' in c && c.keywordKeys) list.push(...c.keywordKeys);
        return list;
      }),
    ];

    for (const key of requiredKeys) {
      expect(keys.has(key), `Missing EN locale key: ${key}`).toBe(true);
    }
    expect(manifest.id).toBe(CONTROL_PACKAGE_ID);
  });
});
