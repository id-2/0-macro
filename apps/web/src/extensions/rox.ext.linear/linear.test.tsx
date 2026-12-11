import type { ExtensionManifest, Host } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { render } from 'solid-js/web';
import { describe, expect, it } from 'vitest';
import extensionModule from './index';
import {
  diagnoseLinear,
  extractIssueData,
  isValidIssueKey,
  safeHttpsUrl,
} from './model';
import rawManifest from './rox-extension.json';
import { LinearIssueCard } from './views';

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

describe('rox.ext.linear (D17)', () => {
  it('success: validates issue key and renders LinearIssueCard with safe link', () => {
    expect(isValidIssueKey('ENG-1')).toBe(true);
    expect(isValidIssueKey('bad key')).toBe(false);
    expect(safeHttpsUrl('javascript:alert(1)')).toBeUndefined();

    const container = document.createElement('div');
    const fakeHost = {
      ui: { t: (k: string) => k },
    } as unknown as Host;

    const dispose = render(
      () => (
        <LinearIssueCard
          host={fakeHost}
          callId="c1"
          result={{
            data: {
              key: 'ENG-1',
              title: 'Fix login',
              state: 'In Progress',
              assignee: 'Alice',
              url: 'https://linear.app/acme/issue/ENG-1',
            },
          }}
        />
      ),
      container
    );
    expect(container.textContent).toContain('ENG-1');
    expect(container.textContent).toContain('Fix login');
    expect(container.querySelector('a')?.getAttribute('href')).toBe(
      'https://linear.app/acme/issue/ENG-1'
    );
    dispose();
  });

  it('negative: strips unsafe URLs and reports consent revocation immediately', async () => {
    const parsed = extractIssueData({
      data: { key: 'ENG-2', title: 'XSS check', url: 'javascript:alert(1)' },
    });
    expect(parsed?.url).toBeUndefined();

    const revokedHost = {
      permissions: { has: () => false },
    } as unknown as Host;
    const findings = await diagnoseLinear(revokedHost);
    expect(findings[0]?.code).toBe('consent_revoked');
  });

  it('cleanup: disable unregisters all web contributions and stops events', async () => {
    const host = createTestHost({
      manifest: webManifest(),
      module: extensionModule,
    });
    await host.activate();
    expect(host.registrations().chatCard).toBe(1);
    expect(host.registrations().command).toBe(1);
    expect(host.registrations().settingsPage).toBe(1);

    await host.deactivate();
    expect(Object.values(host.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(
      await host.emit({ name: 'session.updated', payload: { sessionId: 's1' } })
    ).toBe(0);
  });
});
