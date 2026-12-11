import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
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
  it('registers its tool and card on activate and nothing after disable', async () => {
    const host = createTestHost({ manifest, module: testModule });
    await host.activate();
    expect(host.registrations().agentTool).toBe(1);
    expect(host.registrations().chatCard).toBe(1);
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
      granted: ['sessions.read'],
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
});
