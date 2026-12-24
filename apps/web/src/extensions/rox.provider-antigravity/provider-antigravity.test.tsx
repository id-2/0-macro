// Web unit tests for `rox.provider-antigravity`.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import module from './index';
import {
  type AntigravitySessionState,
  classifyQuotaLevel,
  isValidAntigravityExecutable,
} from './model';
import rawManifest from './rox-extension.json';
import { AntigravityPanel, ProviderIconSlot } from './views';

const SESSION_ID = '0190a000-0000-7000-8000-00000000a001';
const manifest = rawManifest as unknown as ExtensionManifest;

function makeTestKit(): ExtensionUiKit {
  const pass = (p: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
    'aria-label'?: string;
  }) => (
    <div
      class={p.class}
      data-testid={p['data-testid']}
      aria-label={p['aria-label']}
    >
      {p.children}
    </div>
  );
  const Card = Object.assign(pass, {
    Header: pass,
    Body: pass,
    Footer: pass,
    Title: pass,
    Description: pass,
  });
  const Panel = Object.assign(pass, {
    Header: pass,
    Toolbar: pass,
    Body: pass,
    Footer: pass,
  });
  const Select = Object.assign(
    (p: {
      options?: Array<{ value: string; label: string }>;
      value?: { value: string; label: string };
      'aria-label'?: string;
      'data-testid'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={p['aria-label']}
        data-testid={p['data-testid']}
        value={p.value?.value ?? ''}
        onChange={(event) => {
          const opt =
            p.options?.find(
              (item) => item.value === event.currentTarget.value
            ) ?? null;
          p.onChange?.(opt);
        }}
      >
        <For each={p.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    {
      Trigger: pass,
      Value: () => null,
      Icon: () => null,
      Content: pass,
      Listbox: () => null,
    }
  );
  return {
    Card,
    Panel,
    Surface: pass,
    Button: (p: {
      children?: JSX.Element;
      disabled?: boolean;
      'data-testid'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={p.disabled}
        data-testid={p['data-testid']}
        onClick={() => p.onClick?.()}
      >
        {p.children}
      </button>
    ),
    ButtonGroup: pass,
    Input: pass,
    InputGroup: pass,
    TextField: pass,
    Select,
    Checkbox: pass,
    ToggleSwitch: pass,
    Slider: pass,
    Tabs: (p: {
      options?: Array<{ value: string; label: string }>;
      value?: string;
      'aria-label'?: string;
      onChange?: (next: string) => void;
    }) => (
      <div role="tablist" aria-label={p['aria-label']}>
        <For each={p.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              aria-selected={p.value === opt.value}
              onClick={() => p.onChange?.(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    TabSelector: pass,
    Dialog: pass,
    ConfirmDialog: pass,
    Dropdown: pass,
    Tooltip: pass,
    HoverCard: pass,
    Badge: (p: {
      children?: JSX.Element;
      'data-testid'?: string;
      'data-provider'?: string;
      'aria-label'?: string;
    }) => (
      <span
        data-testid={p['data-testid']}
        data-provider={p['data-provider']}
        aria-label={p['aria-label']}
      >
        {p.children}
      </span>
    ),
    CountBadge: pass,
    ProgressRing: (p: { fraction?: number | null }) => (
      <span
        data-testid="progress-ring"
        data-fraction={p.fraction === null ? 'null' : String(p.fraction)}
      />
    ),
    ProgressPill: (p: { label?: string; 'data-testid'?: string }) => (
      <span data-testid={p['data-testid'] ?? 'progress-pill'}>{p.label}</span>
    ),
    Spinner: pass,
    Skeleton: {},
    EmptyStatePanel: (p: { description?: string }) => (
      <div role="status">{p.description}</div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: pass,
    CommandMenuShell: pass,
    ViewShell: pass,
    SplitPanel: pass,
    DiffView: {},
    QueryChart: pass,
    Kanban: pass,
    Gantt: {},
    CodeMirror: pass,
    LexicalMarkdown: pass,
    toast: {
      success: vi.fn(),
      failure: vi.fn(),
      alert: vi.fn(),
      loading: vi.fn(),
      promise: (v: unknown) => v,
      embed: vi.fn(),
      custom: vi.fn(),
      dismiss: vi.fn(),
      isNewest: () => false,
    },
  };
}

function makeHost(
  granted: Set<string>,
  initialSettings?: Record<string, string>,
  sessionState?: AntigravitySessionState
): Host & { store: Map<string, unknown>; settingWrites: Map<string, unknown> } {
  const store = new Map<string, unknown>();
  if (sessionState) {
    store.set(`session/${SESSION_ID}/state`, sessionState);
  }
  const settingWrites = new Map<string, unknown>();
  const settings = new Map<string, unknown>([
    ['executable-path', initialSettings?.['executable-path'] ?? 'agy'],
    ['model', initialSettings?.model ?? 'gemini-2.5-pro'],
    ['reasoning-effort', initialSettings?.['reasoning-effort'] ?? 'medium'],
  ]);
  return {
    store,
    settingWrites,
    context: {
      packageId: 'rox.provider-antigravity',
      version: '0.1.0',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: vi.fn(),
      t: (key, values) => {
        if (!values) return key;
        return `${key}:${JSON.stringify(values)}`;
      },
      openBeside: async () => {},
    },
    data: {} as Host['data'],
    storage: {
      get: async (k) =>
        store.has(k)
          ? ({ value: store.get(k), revision: 1 } as never)
          : undefined,
      set: async (k, v) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async () => [...store.keys()],
    },
    permissions: {
      has: (cap) => granted.has(cap),
      onChange: () => () => {},
    },
    settings: {
      get: (k) => settings.get(k) as never,
      set: async (k, v) => {
        settings.set(k, v);
        settingWrites.set(k, v);
      },
      onChange: () => () => {},
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
  };
}

beforeEach(() => registerExtensionUiKit(makeTestKit()));
afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.provider-antigravity', () => {
  it('registers slot, panel, adapter, and tool contributions on activate', async () => {
    const testModule = {
      ...module,
      handlers: {
        ...module.handlers,
        adapterAntigravity: async () => ({}),
        toolRun: async () => ({ ok: true }),
      },
    };
    const host = createTestHost({ manifest, module: testModule });
    await host.activate();
    expect(host.registrations().slot).toBe(1);
    expect(host.registrations().panel).toBe(1);
    expect(host.registrations().executorAdapter).toBe(1);
    expect(host.registrations().agentTool).toBe(1);
    await host.deactivate();
    expect(host.state).toBe('disabled');
  });

  it('renders provider icon slot, quota pills, model/reasoning selectors, and compaction actions', async () => {
    const host = makeHost(
      new Set(['sessions.read', 'process.launch']),
      undefined,
      {
        sessionId: SESSION_ID,
        model: 'gemini-2.5-pro',
        reasoning: 'medium',
        runtimeConnected: true,
        quotas: [
          {
            id: 'five-hour',
            label: '5h',
            usedPercent: 84,
            resetsAt: '12:00Z',
          },
          { id: 'weekly', label: '7d', usedPercent: 32, resetsAt: 'Fri' },
        ],
        compaction: {
          state: 'compacted',
          contextUsedTokens: 64000,
          contextLimitTokens: 200000,
          lastCompactedAt: '2026-12-21T10:00:00Z',
          forkedFromSessionId: 'sess-origin',
          forkCount: 2,
        },
      }
    );

    render(() => (
      <div>
        <ProviderIconSlot
          host={host}
          slot="provider-icon"
          props={{ provider: 'antigravity' }}
        />
        <AntigravityPanel
          host={host}
          target={{ type: 'agent-session', id: SESSION_ID, title: 'Session' }}
        />
      </div>
    ));

    expect(
      screen.getAllByTestId('antigravity-provider-icon')[0]?.textContent
    ).toContain('AG');
    expect(
      await screen.findByTestId('antigravity-quota-pill-five-hour')
    ).toBeTruthy();

    fireEvent.change(screen.getByTestId('antigravity-model-select'), {
      target: { value: 'gemini-2.5-flash' },
    });
    expect(host.settingWrites.get('model')).toBe('gemini-2.5-flash');

    fireEvent.change(screen.getByTestId('antigravity-reasoning-select'), {
      target: { value: 'high' },
    });
    expect(host.settingWrites.get('reasoning-effort')).toBe('high');

    fireEvent.click(screen.getByRole('tab', { name: 'tab_compaction' }));
    expect(
      await screen.findByTestId('antigravity-compaction-card')
    ).toBeTruthy();

    fireEvent.click(screen.getByTestId('antigravity-compact-btn'));
    await waitFor(() => {
      expect(host.store.has(`control/${SESSION_ID}/compact`)).toBe(true);
      expect(
        (screen.getByTestId('antigravity-fork-btn') as HTMLButtonElement)
          .disabled
      ).toBe(false);
    });
    fireEvent.click(screen.getByTestId('antigravity-fork-btn'));
    await waitFor(() => {
      expect(host.store.has(`control/${SESSION_ID}/fork`)).toBe(true);
    });
  });

  it('diagnoses missing permissions and invalid settings cleanly', async () => {
    expect(isValidAntigravityExecutable('agy')).toBe(true);
    expect(isValidAntigravityExecutable('/bin/sh')).toBe(false);
    expect(classifyQuotaLevel(null)).toBe('unknown');
    expect(classifyQuotaLevel(82)).toBe('warn');
    expect(classifyQuotaLevel(97)).toBe('critical');

    const badHost = makeHost(new Set(), {
      'executable-path': '/usr/bin/bash',
      'reasoning-effort': 'turbo',
    });
    const issues = await module.diagnose?.(badHost);
    expect(issues?.map((i) => i.code)).toEqual([
      'permission_revoked',
      'permission_revoked',
      'invalid_setting',
      'invalid_setting',
    ]);
  });
});
