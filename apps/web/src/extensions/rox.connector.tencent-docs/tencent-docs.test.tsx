import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from 'solid-js/web';
import { describe, expect, it } from 'vitest';
import extensionModule from './index';
import { checkToolAllowed } from './policy';
import rawManifest from './rox-extension.json';
import { TencentDocsCard } from './views';

function webManifest(): ExtensionManifest {
  const m = rawManifest as unknown as ExtensionManifest;
  return {
    ...m,
    contributions: m.contributions.filter(
      (c) =>
        c.kind !== 'agentTool' &&
        !(c.kind === 'eventHandler' && c.runsOn === 'server')
    ),
  };
}

describe('rox.connector.tencent-docs (D29)', () => {
  it('success: allows sheet.get in read-only mode and renders 2-row test table', () => {
    expect(checkToolAllowed('read-only', 'sheet.get')).toEqual({ ok: true });

    const container = document.createElement('div');
    const fakeHost = { ui: { t: (k: string) => k } } as unknown as Host;
    const dispose = render(
      () => (
        <TencentDocsCard
          host={fakeHost}
          callId="c1"
          result={{
            data: {
              docId: 'T1',
              title: 'Q4 Inventory',
              headers: ['Item', 'Qty'],
              rows: [
                ['Laptop', '10'],
                ['Monitor', '20'],
              ],
              accessMode: 'read-only',
            },
          }}
        />
      ),
      container
    );
    expect(container.textContent).toContain('Q4 Inventory');
    expect(container.textContent).toContain('Laptop');
    expect(container.textContent).toContain('Monitor');
    expect(container.querySelectorAll('tbody tr').length).toBe(2);
    dispose();
  });

  it('negative: stops edit attempt and unknown tools in read-only mode before any API call', () => {
    expect(checkToolAllowed('read-only', 'sheet.update', false)).toEqual({
      ok: false,
      code: 'tencent-docs/read-only',
    });
    expect(checkToolAllowed('read-only', 'doc.delete_all', false)).toEqual({
      ok: false,
      code: 'tencent-docs/unknown-tool',
    });
    // Even in read-write mode, autonomous agent write without user click is refused.
    expect(checkToolAllowed('read-write', 'sheet.update', false)).toEqual({
      ok: false,
      code: 'permission_denied',
    });
  });

  it('cleanup: disable unregisters all contributions and drops event listeners', async () => {
    const host = createTestHost({
      manifest: webManifest(),
      module: extensionModule,
    });
    await host.activate();
    expect(host.registrations().settingsPage).toBe(1);
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().command).toBe(1);

    await host.deactivate();
    expect(Object.values(host.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(await host.emit({ name: 'session.updated', payload: {} })).toBe(0);
  });
});
