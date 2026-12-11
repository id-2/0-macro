import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from 'solid-js/web';
import { describe, expect, it } from 'vitest';
import extensionModule from './index';
import { diagnoseNotion, extractBlockCard } from './model';
import rawManifest from './rox-extension.json';
import { NotionPageCard } from './views';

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

describe('rox.ext.notion (D18)', () => {
  it('success: renders NotionPageCard for attached page block', () => {
    const container = document.createElement('div');
    const fakeHost = { ui: { t: (k: string) => k } } as unknown as Host;
    const dispose = render(
      () => (
        <NotionPageCard
          host={fakeHost}
          callId="c1"
          result={{
            data: {
              pageId: 'P1',
              pageTitle: 'Q4 Launch Plan',
              blockId: 'B1',
              text: 'Hello',
              url: 'https://www.notion.so/Q4-Launch-Plan-P1',
            },
          }}
        />
      ),
      container
    );
    expect(container.textContent).toContain('Q4 Launch Plan');
    expect(container.textContent).toContain('Hello');
    expect(container.querySelector('a')?.getAttribute('href')).toBe(
      'https://www.notion.so/Q4-Launch-Plan-P1'
    );
    dispose();
  });

  it('negative: rejects non-https URLs and reports revoked consent in diagnose', async () => {
    const card = extractBlockCard({
      data: {
        pageId: 'P1',
        pageTitle: 'Doc',
        blockId: 'B1',
        text: 'Hi',
        url: 'javascript:evil()',
      },
    });
    expect(card?.url).toBeUndefined();

    const revoked = { permissions: { has: () => false } } as unknown as Host;
    const diag = await diagnoseNotion(revoked);
    expect(diag[0]?.code).toBe('consent_revoked');
  });

  it('cleanup: disable unregisters all contributions and leaves zero handlers', async () => {
    const host = createTestHost({
      manifest: webManifest(),
      module: extensionModule,
    });
    await host.activate();
    expect(host.registrations().objectAction).toBe(1);
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().settingsPage).toBe(1);

    await host.deactivate();
    expect(Object.values(host.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(await host.emit({ name: 'session.updated', payload: {} })).toBe(0);
  });
});
