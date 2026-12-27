// Web unit tests for `rox.agent.action-review`: success, slot diff/risk, rule editor, diagnose, cleanup.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost, ExtensionError } from '@rox-one/extension-sdk/testing';
import {
  getExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { fireEvent, render } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import module from './index';
import {
  ADVISOR_RULES_STORAGE_KEY,
  type AdvisorRule,
  evaluateAdvisorRules,
  isValidAdvisorRule,
  loadReviews,
  parseSummaryDiff,
} from './model';
import { refreshSubscribers } from './refresh';
import rawManifest from './rox-extension.json';
import { ApprovalDetailSlot, ReviewCard, ReviewPanel } from './views';

const SESSION = '0190a000-0000-7000-8000-000000000111';
const manifest = rawManifest as unknown as ExtensionManifest;
const webManifest: ExtensionManifest = {
  ...manifest,
  contributions: manifest.contributions.filter(
    (c) =>
      c.kind !== 'agentTool' &&
      c.kind !== 'backgroundTask' &&
      c.kind !== 'executorAdapter' &&
      c.kind !== 'beforeToolCallAdvisor' &&
      !(c.kind === 'eventHandler' && c.runsOn === 'server')
  ),
};

function installMockUiKit() {
  const base = getExtensionUiKit();
  const Card = Object.assign(
    (p: any) => (
      <div
        data-sdk="card"
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
      >
        {p.children}
      </div>
    ),
    {
      Header: (p: any) => <div>{p.children}</div>,
      Body: (p: any) => <div>{p.children}</div>,
      Footer: (p: any) => <div>{p.children}</div>,
      Title: (p: any) => <strong>{p.children}</strong>,
      Description: (p: any) => <p>{p.children}</p>,
      Metadata: (p: any) => <span>{p.children}</span>,
      Actions: (p: any) => <div>{p.children}</div>,
    }
  );
  registerExtensionUiKit({
    ...base,
    Card,
    Badge: (p: any) => (
      <span
        data-sdk="badge"
        data-variant={p.variant}
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
      >
        {p.children}
      </span>
    ),
    Button: (p: any) => (
      <button
        type="button"
        data-sdk="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        aria-label={p['aria-label']}
        onClick={p.onClick}
      >
        {p.children}
      </button>
    ),
    Input: (p: any) => (
      <input
        data-sdk="input"
        data-testid={p['data-testid']}
        value={p.value ?? ''}
        placeholder={p.placeholder}
        aria-label={p['aria-label']}
        onInput={p.onInput}
      />
    ),
    ToggleSwitch: (p: any) => (
      <input
        type="checkbox"
        role="switch"
        data-sdk="toggle"
        checked={Boolean(p.checked)}
        disabled={p.disabled}
        aria-label={p['aria-label'] ?? p.label}
        onChange={(e) => p.onChange?.(e.currentTarget.checked)}
      />
    ),
    Select: Object.assign(
      (p: any) => (
        <div data-sdk="select" aria-label={p['aria-label']}>
          {(p.options ?? []).map((opt: any) => (
            <button type="button" onClick={() => p.onChange?.(opt)}>
              {opt.label}
            </button>
          ))}
          {p.children}
        </div>
      ),
      {
        Trigger: (p: any) => <div>{p.children}</div>,
        Value: () => null,
        Icon: () => null,
        Content: () => null,
        Listbox: () => null,
      }
    ),
    Tabs: (p: any) => (
      <div role="tablist" data-sdk="tabs" aria-label={p['aria-label']}>
        {(p.options ?? []).map((opt: any) => (
          <button
            type="button"
            role="tab"
            aria-selected={p.value === opt.value}
            onClick={() => p.onChange?.(opt.value)}
          >
            {opt.label}
          </button>
        ))}
      </div>
    ),
    EmptyStatePanel: (p: any) => (
      <div role="status" data-sdk="empty-state">
        {p.description}
        {p.children}
      </div>
    ),
    DiffView: {
      Root: (p: any) => (
        <div data-sdk="diff-view" data-patch={p.patch}>
          {p.children}
        </div>
      ),
      Stack: () => <div data-sdk="diff-stack" />,
      StyleToggle: (p: any) => (
        <button
          type="button"
          data-sdk="diff-style"
          onClick={() =>
            p.onChange?.(p.value === 'unified' ? 'split' : 'unified')
          }
        >
          {p.value}
        </button>
      ),
    },
  });
}

function fakeHost(
  visible: string[],
  granted: Set<string>,
  initialRules: AdvisorRule[] = []
): Host & { reads: string[]; store: Map<string, unknown> } {
  const reads: string[] = [];
  const store = new Map<string, unknown>([
    [`session/${SESSION}/reviews`, ['c-forbidden']],
    [
      `review/${SESSION}/c-forbidden`,
      {
        callId: 'c-forbidden',
        sessionId: SESSION,
        toolName: 'write_file',
        modelDecision: 'allow',
        risk: 'low',
        reason: null,
        hostVerdict: 'refuse',
        effectiveVerdict: 'refuse',
      },
    ],
    [ADVISOR_RULES_STORAGE_KEY, initialRules],
  ]);
  return {
    reads,
    store,
    context: {
      packageId: 'rox.agent.action-review',
      version: '0.1.3',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: () => {},
      t: (k) => k,
      openBeside: async () => {},
    },
    data: {
      sessions: {
        get: async (id: string) => {
          if (!visible.includes(id)) throw new ExtensionError('not_found');
          return {
            ref: { type: 'agent-session', id, title: id },
            status: 'running',
          };
        },
      },
    } as unknown as Host['data'],
    storage: {
      get: async (k: string) => {
        reads.push(k);
        return store.has(k)
          ? ({ value: store.get(k), revision: 1 } as never)
          : undefined;
      },
      set: async (k: string, v: unknown) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k: string) => {
        store.delete(k);
      },
      list: async () => [...store.keys()],
    },
    permissions: { has: (c) => granted.has(c), onChange: () => () => {} },
    settings: {
      get: (k: string) =>
        (k === 'fail-closed' ? true : 'recommend-and-hold') as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

describe('rox.agent.action-review web', () => {
  beforeEach(() => installMockUiKit());
  afterEach(() => resetExtensionUiKit());

  it('success: renders held recommendation and host-refused audit row safely', async () => {
    const host = fakeHost([SESSION], new Set(['sessions.read', 'model.call']));
    const items = await loadReviews(host, SESSION);
    expect(items[0]?.effectiveVerdict).toBe('refuse');

    const card = render(() =>
      ReviewCard({
        host,
        callId: 'c1',
        result: {
          sessionId: SESSION,
          reviews: [
            {
              callId: 'c-hold',
              sessionId: SESSION,
              toolName: 'write_file',
              modelDecision: 'deny',
              risk: 'medium',
              reason: '<script>alert(1)</script>external write',
              hostVerdict: 'run',
              effectiveVerdict: 'prompt',
            },
            items[0]!,
          ],
        },
      })
    );
    expect(card.container.querySelector('script')).toBeNull();
    expect(card.getByTestId('review-row-c-hold').textContent).toContain(
      'external write'
    );
    expect(card.getByTestId('review-row-c-forbidden').textContent).toContain(
      'ui_effective_refuse'
    );
    card.unmount();

    const panel = render(() =>
      ReviewPanel({
        host,
        target: { type: 'agent-session', id: SESSION, title: 's' },
      })
    );
    expect(await panel.findByText('ui_effective_refuse')).toBeTruthy();
    panel.unmount();
  });

  it('success: renders approval-detail slot diff card and persists monotonic advisor rules', async () => {
    const existingRule: AdvisorRule = {
      id: 'r1',
      toolPattern: 'write_*',
      riskLevel: 'high',
      action: 'hold',
      enabled: true,
      reason: 'Confirm file edits',
    };
    expect(isValidAdvisorRule(existingRule)).toBe(true);
    expect(
      evaluateAdvisorRules([existingRule], 'write_file').map((r) => r.id)
    ).toEqual(['r1']);
    const patch = '--- a/file.ts\n+++ b/file.ts\n@@ -1 +1 @@\n-old\n+new';
    expect(parseSummaryDiff(patch, 'write_file')?.additions).toBe(1);

    const host = fakeHost([SESSION], new Set(['sessions.read', 'model.call']), [
      existingRule,
    ]);
    const slotView = render(() =>
      ApprovalDetailSlot({
        host,
        slot: 'approval-detail',
        props: {
          sessionId: SESSION,
          requestId: 'c-forbidden',
          toolName: 'write_file',
          summary: patch,
        },
      })
    );
    expect(await slotView.findByTestId('approval-diff')).toBeTruthy();
    expect(
      slotView.container.querySelector('[data-sdk="diff-view"]')
    ).toBeTruthy();
    slotView.unmount();

    const panel = render(() =>
      ReviewPanel({
        host,
        target: { type: 'agent-session', id: SESSION, title: 's' },
      })
    );
    fireEvent.click(panel.getByRole('tab', { name: 'ui_tab_rules' }));
    const patternInput = (await panel.findByTestId(
      'advisor-rule-pattern'
    )) as HTMLInputElement;
    const reasonInput = panel.getByTestId(
      'advisor-rule-reason'
    ) as HTMLInputElement;
    fireEvent.input(patternInput, { target: { value: 'shell*' } });
    fireEvent.input(reasonInput, {
      target: { value: 'Review shell commands' },
    });
    fireEvent.click(panel.getByTestId('advisor-rule-add-btn'));
    await Promise.resolve();
    await Promise.resolve();
    const saved = host.store.get(ADVISOR_RULES_STORAGE_KEY) as AdvisorRule[];
    expect(saved.some((r) => r.toolPattern === 'shell*')).toBe(true);
    panel.unmount();
  });

  it('negative: refuses inaccessible session before storage read and flags revoked model.call', async () => {
    const host = fakeHost([], new Set(['sessions.read']));
    await expect(loadReviews(host, SESSION)).rejects.toMatchObject({
      code: 'not_found',
    });
    expect(host.reads).toEqual([]);

    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.messageKey)).toEqual([
      'diag_model_call_missing',
    ]);
  });

  it('cleanup: disable clears all registrations and listeners cleanly', async () => {
    const testHost = createTestHost({
      manifest: webManifest,
      module,
      granted: ['sessions.read', 'model.call'],
    });
    await testHost.activate();
    expect(testHost.registrations()).toMatchObject({
      chatCard: 1,
      panel: 1,
      settingsPage: 1,
      slot: 1,
      eventHandler: 1,
    });
    await testHost.deactivate();
    expect(Object.values(testHost.registrations()).every((n) => n === 0)).toBe(
      true
    );
    expect(refreshSubscribers()).toBe(0);
    expect(
      await testHost.emit({
        name: 'session.updated',
        payload: { sessionId: SESSION },
      })
    ).toBe(0);
  });
});
