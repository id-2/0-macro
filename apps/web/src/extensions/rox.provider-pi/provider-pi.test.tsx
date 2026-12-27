// Web unit tests for `rox.provider-pi`.

import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import module from './index';
import {
  compactionSavingsPercent,
  isCompactionStrategy,
  isValidPiExecutable,
  type PiSessionState,
} from './model';
import rawManifest from './rox-extension.json';
import { PiPanel, ProviderIconSlot } from './views';

const SESSION_ID = '0190a000-0000-7000-8000-00000000b001';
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
    ToggleSwitch: (p: {
      label?: string;
      checked?: boolean;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={p.checked}
          onChange={(e) => p.onChange?.(e.currentTarget.checked)}
        />
        <span>{p.label}</span>
      </label>
    ),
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
  initialSettings?: Record<string, string | boolean>,
  sessionState?: PiSessionState
): Host & { store: Map<string, unknown>; settingWrites: Map<string, unknown> } {
  const store = new Map<string, unknown>();
  if (sessionState) {
    store.set(`session/${SESSION_ID}/state`, sessionState);
  }
  const settingWrites = new Map<string, unknown>();
  const settings = new Map<string, unknown>([
    ['executable-path', initialSettings?.['executable-path'] ?? 'pi'],
    ['compaction-strategy', initialSettings?.['compaction-strategy'] ?? 'auto'],
    ['allow-message-edits', initialSettings?.['allow-message-edits'] ?? true],
  ]);
  return {
    store,
    settingWrites,
    context: {
      packageId: 'rox.provider-pi',
      version: '0.1.0',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: vi.fn(),
      t: (key, values) => (values ? `${key}:${JSON.stringify(values)}` : key),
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

describe('rox.provider-pi', () => {
  it('registers slot, panel, adapter, and tool contributions on activate', async () => {
    const testModule = {
      ...module,
      handlers: {
        ...module.handlers,
        adapterPi: async () => ({}),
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

  it('renders message edits, compaction savings, controls, and provider icon slot', async () => {
    const host = makeHost(
      new Set(['sessions.read', 'process.launch']),
      undefined,
      {
        sessionId: SESSION_ID,
        runtimeConnected: true,
        paused: false,
        edits: [
          {
            messageId: 'msg-12',
            revision: 3,
            summary: 'Clarified migration scope',
            editedAt: '2026-12-21T11:00:00Z',
          },
        ],
        compaction: {
          tokensBefore: 100000,
          tokensAfter: 40000,
          lastRunAt: '2026-12-21T11:05:00Z',
        },
      }
    );

    render(() => (
      <div>
        <ProviderIconSlot
          host={host}
          slot="provider-icon"
          props={{ provider: 'pi' }}
        />
        <PiPanel
          host={host}
          target={{ type: 'agent-session', id: SESSION_ID, title: 'Session' }}
        />
      </div>
    ));

    expect(screen.getAllByTestId('pi-provider-icon')[0]?.textContent).toContain(
      'PI'
    );
    expect(await screen.findByText('Clarified migration scope')).toBeTruthy();

    fireEvent.click(screen.getByLabelText('setting_allow_edits_label'));
    expect(host.settingWrites.get('allow-message-edits')).toBe(false);

    fireEvent.change(screen.getByTestId('pi-strategy-select'), {
      target: { value: 'preserve-recent' },
    });
    expect(host.settingWrites.get('compaction-strategy')).toBe(
      'preserve-recent'
    );

    fireEvent.click(screen.getByTestId('pi-compact-btn'));
    fireEvent.click(screen.getByTestId('pi-pause-btn'));
    fireEvent.click(screen.getByTestId('pi-cancel-btn'));
    expect(host.store.has(`control/${SESSION_ID}/compact`)).toBe(true);
    expect(host.store.has(`control/${SESSION_ID}/pause`)).toBe(true);
    expect(host.store.has(`control/${SESSION_ID}/cancel`)).toBe(true);

    fireEvent.click(screen.getByRole('tab', { name: 'tab_compaction' }));
    expect(
      (await screen.findByTestId('pi-savings-pill')).textContent
    ).toContain('60');
  });

  it('validates settings and computes compaction savings safely', async () => {
    expect(isValidPiExecutable('pi')).toBe(true);
    expect(isValidPiExecutable('/bin/cat')).toBe(false);
    expect(isCompactionStrategy('manual')).toBe(true);
    expect(isCompactionStrategy('aggressive')).toBe(false);
    expect(
      compactionSavingsPercent({
        tokensBefore: 0,
        tokensAfter: 0,
        lastRunAt: null,
      })
    ).toBeNull();
    expect(
      compactionSavingsPercent({
        tokensBefore: 1000,
        tokensAfter: 250,
        lastRunAt: null,
      })
    ).toBe(75);

    const badHost = makeHost(new Set(), {
      'executable-path': 'node',
      'compaction-strategy': 'drop-all',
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
