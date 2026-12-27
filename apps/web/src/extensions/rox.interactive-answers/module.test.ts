import type { ExtensionManifest } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import { parseSafeDirective } from './directive';
import module from './index';
import manifestJson from './rox-extension.json';

const manifest = manifestJson as unknown as ExtensionManifest;

// The test host resolves every handler from one module. `toolPresent` is the
// server handler (crates/extension_packages/src/interactive_answers, tested
// in Rust); this stand-in only lets the host register the tool row.
const serverStandIn = { text: 'server' };
const testModule = {
  ...module,
  handlers: { ...module.handlers, toolPresent: async () => serverStandIn },
};

function liveCount(counts: Record<string, number>) {
  return Object.values(counts).reduce((sum, count) => sum + count, 0);
}

describe('rox.interactive-answers', () => {
  it('registers its tool, card and message-directive slot on activate and nothing after disable', async () => {
    const host = createTestHost({ manifest, module: testModule });
    await host.activate();
    expect(host.registrations().agentTool).toBe(1);
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().slot).toBe(1);
    await host.deactivate();
    expect(host.state).toBe('disabled');
    expect(liveCount(host.registrations())).toBe(0);
    // A disabled package's tool is not callable.
    await expect(host.callAgentTool('present', { view: {} })).rejects.toThrow(
      'deactivated'
    );
  });

  it('keeps its settings and registers again after re-enable', async () => {
    const host = createTestHost({
      manifest,
      module: testModule,
      settings: { 'allow-choices': false },
    });
    await host.activate();
    await host.deactivate();
    await host.activate();
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().agentTool).toBe(1);
    expect(host.registrations().slot).toBe(1);
  });

  it('deactivates when sessions.read, which its tool requires, is revoked', async () => {
    const host = createTestHost({ manifest, module: testModule });
    await host.activate();
    await host.revoke('sessions.read');
    expect(host.state).toBe('disabled');
    expect(liveCount(host.registrations())).toBe(0);
  });

  it('diagnoses a revoked sessions.write without touching host data', async () => {
    const host = createTestHost({
      manifest,
      module: testModule,
      granted: ['sessions.read', 'messages.read'],
    });
    await host.activate();
    expect(host.state).toBe('active');
    const diagnose = module.diagnose;
    expect(diagnose).toBeDefined();
    // The test host does not expose its Host object; a minimal stand-in
    // carries only the permission check the diagnosis reads.
    const problems = await diagnose?.({
      permissions: { has: () => false, onChange: () => () => {} },
    } as never);
    expect(problems).toEqual([
      { code: 'permission_revoked', messageKey: 'error_permission_revoked' },
    ]);
    expect(host.calls()).toEqual([]);
  });

  it('parses safe declarative directives and blocks non-https card urls', () => {
    expect(
      parseSafeDirective({
        name: 'callout',
        attrs: { title: 'Note', body: 'Ready', tone: 'good' },
        raw: '::callout{title="Note" body="Ready" tone="good"}',
      })
    ).toEqual({
      kind: 'callout',
      title: 'Note',
      body: 'Ready',
      tone: 'good',
    });

    expect(
      parseSafeDirective({
        name: 'card',
        attrs: { title: 'Unsafe', url: 'javascript:alert(1)' },
        raw: '::card{title="Unsafe" url="javascript:alert(1)"}',
      })
    ).toEqual({
      kind: 'card',
      title: 'Unsafe',
      body: undefined,
      url: undefined,
      blockedUrl: true,
    });

    expect(
      parseSafeDirective({
        name: 'unknown',
        attrs: {},
        raw: '::unknown{}',
      })
    ).toEqual({
      kind: 'fallback',
      name: 'unknown',
      raw: '::unknown{}',
    });
  });
});
