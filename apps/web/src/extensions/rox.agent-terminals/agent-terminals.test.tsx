import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount, streamStore } from './index';
import { appendBoundedLines, parseTerminalSizePreset } from './model';
import previousMod from './previous/index';
import previousManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';

const withServerHandlers = (m: typeof mod) => ({
  ...m,
  handlers: {
    ...m.handlers,
    terminalAdapter: async () => ({}),
    toolTerminalOpen: async () => ({}),
    toolTerminalSend: async () => ({}),
    toolTerminalRead: async () => ({}),
    toolTerminalSignal: async () => ({}),
    toolTerminalClose: async () => ({}),
    toolTerminalList: async () => ({}),
  },
});

describe('rox.agent-terminals', () => {
  it('observes terminal output, takes over control, and stops the command', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read', 'process.launch'],
    });
    await host.activate();
    expect(host.registrations().agentTool).toBe(6);
    expect(host.registrations().executorAdapter).toBe(1);

    streamStore().upsert({
      terminalId: 'term-1',
      profileId: 'profile-test',
      name: 'dev-loop',
      controller: 'agent',
      status: 'running',
      lines: ['tick-1', 'tick-2'],
    });

    await host.runObjectAction('take-over', [
      { type: 'agent-session', id: 'term-1', title: 'dev-loop' },
    ]);
    expect(
      streamStore().getForProfile('profile-test', 'term-1')?.controller
    ).toBe('user');

    await host.runObjectAction('stop-terminal', [
      { type: 'agent-session', id: 'term-1', title: 'dev-loop' },
    ]);
    expect(streamStore().getForProfile('profile-test', 'term-1')?.status).toBe(
      'closed'
    );

    await host.deactivate();
  });

  it('blocks another profile from seeing the stream or taking control', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read', 'process.launch'],
    });
    await host.activate();

    streamStore().upsert({
      terminalId: 'term-secret',
      profileId: 'profile-other',
      name: 'private-shell',
      controller: 'agent',
      status: 'running',
      lines: ['TOP_SECRET_OUTPUT'],
    });

    // Profile "profile-test" sees empty list and null for term-secret.
    expect(streamStore().listForProfile('profile-test')).toHaveLength(0);
    expect(
      streamStore().getForProfile('profile-test', 'term-secret')
    ).toBeNull();
    expect(streamStore().takeOver('profile-test', 'term-secret')).toBeNull();

    await host.deactivate();
  });

  it('bounds scrollback, resizes, sends input, notifies subscribers, and signals cleanly', () => {
    const bounded = appendBoundedLines(['alpha', 'beta'], ['gamma'], 12);
    expect(bounded.lines).toEqual(['beta', 'gamma']);
    expect(bounded.bytes).toBeLessThanOrEqual(12);
    expect(parseTerminalSizePreset('120x36')).toEqual({ cols: 120, rows: 36 });
    expect(parseTerminalSizePreset('invalid')).toEqual({ cols: 160, rows: 40 });

    let updates = 0;
    const unsub = streamStore().subscribe(() => {
      updates += 1;
    });
    streamStore().upsert({
      terminalId: 'pty-1',
      profileId: 'profile-test',
      name: 'build-watch',
      controller: 'agent',
      status: 'running',
      lines: ['ready'],
      maxScrollbackBytes: 64,
    });
    streamStore().resize('profile-test', 'pty-1', 120, 36);
    expect(streamStore().getForProfile('profile-test', 'pty-1')?.cols).toBe(
      120
    );
    streamStore().sendInput('profile-test', 'pty-1', 'echo hi');
    expect(
      streamStore().getForProfile('profile-test', 'pty-1')?.controller
    ).toBe('user');
    streamStore().signal('profile-test', 'pty-1', 'interrupt');
    expect(streamStore().getForProfile('profile-test', 'pty-1')?.status).toBe(
      'running'
    );
    streamStore().signal('profile-test', 'pty-1', 'kill');
    expect(streamStore().getForProfile('profile-test', 'pty-1')?.status).toBe(
      'closed'
    );
    expect(updates).toBeGreaterThanOrEqual(5);
    unsub();
    streamStore().clear();
  });

  it('cleans up all streams and 6 agent tools on disable and supports 0.1.0 rollback', async () => {
    const host = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers(mod),
      granted: ['sessions.read', 'process.launch'],
    });
    await host.activate();
    expect(activeListenerCount()).toBe(1);

    streamStore().upsert({
      terminalId: 't1',
      profileId: 'profile-test',
      name: 't1',
      controller: 'agent',
      status: 'running',
      lines: ['line-1'],
    });
    expect(streamStore().size()).toBe(1);

    await host.deactivate();
    expect(streamStore().size()).toBe(0);
    expect(activeListenerCount()).toBe(0);
    for (const count of Object.values(host.registrations())) {
      expect(count).toBe(0);
    }

    // Version 0.1.0 rollback activates and deactivates cleanly.
    const prevHost = createTestHost({
      manifest: previousManifest as unknown as ExtensionManifest,
      module: withServerHandlers(previousMod),
      granted: ['sessions.read', 'process.launch'],
    });
    await prevHost.activate();
    expect(prevHost.registrations().agentTool).toBe(6);
    await prevHost.deactivate();
    expect(prevHost.registrations().agentTool).toBe(0);
  });
});
