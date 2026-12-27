// Web unit tests for `rox.provider-freehand`.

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
  clampStreamLimit,
  type FreehandSessionState,
  isValidFreehandExecutable,
  isValidProtocolVersion,
} from './model';
import rawManifest from './rox-extension.json';
import { FreehandPanel, ProviderIconSlot } from './views';

const SESSION_ID = '0190a000-0000-7000-8000-00000000f001';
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
  const Slider = Object.assign(
    (p: {
      'aria-label'?: string;
      value?: number[];
      minValue?: number;
      maxValue?: number;
      onChange?: (values: number[]) => void;
    }) => (
      <input
        type="range"
        aria-label={p['aria-label']}
        min={p.minValue}
        max={p.maxValue}
        value={p.value?.[0] ?? 100}
        onInput={(event) => p.onChange?.([Number(event.currentTarget.value)])}
      />
    ),
    {
      Label: pass,
      ValueLabel: () => null,
      Track: pass,
      Fill: () => null,
      Thumb: pass,
      Input: () => null,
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
    Input: (p: {
      value?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={p.value ?? ''}
        aria-label={p['aria-label']}
        data-testid={p['data-testid']}
        onInput={(e) => p.onInput?.(e)}
      />
    ),
    InputGroup: pass,
    TextField: pass,
    Select: pass,
    Checkbox: pass,
    ToggleSwitch: pass,
    Slider,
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
    ProgressRing: pass,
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
  initialSettings?: Record<string, string | number>,
  sessionState?: FreehandSessionState
): Host & { store: Map<string, unknown>; settingWrites: Map<string, unknown> } {
  const store = new Map<string, unknown>();
  if (sessionState) {
    store.set(`session/${SESSION_ID}/state`, sessionState);
  }
  const settingWrites = new Map<string, unknown>();
  const settings = new Map<string, unknown>([
    ['executable-path', initialSettings?.['executable-path'] ?? 'freehand'],
    ['acp-protocol-version', initialSettings?.['acp-protocol-version'] ?? '1'],
    ['stream-buffer-limit', initialSettings?.['stream-buffer-limit'] ?? 100],
  ]);
  return {
    store,
    settingWrites,
    context: {
      packageId: 'rox.provider-freehand',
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

describe('rox.provider-freehand', () => {
  it('registers slot, panel, adapter, and tool contributions on activate', async () => {
    const testModule = {
      ...module,
      handlers: {
        ...module.handlers,
        adapterFreehand: async () => ({}),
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

  it('renders ACP diagnostics, session controls, stream buffer, and provider icon slot', async () => {
    const host = makeHost(
      new Set(['sessions.read', 'process.launch']),
      { 'stream-buffer-limit': 50 },
      {
        sessionId: SESSION_ID,
        connection: 'connected',
        protocolVersion: '1.2',
        paused: false,
        diagnostics: [
          { id: 'binary-check', ok: true, detailCode: 'ok' },
          { id: 'acp-handshake', ok: false, detailCode: 'timeout' },
        ],
        stream: [
          { seq: 1, phase: 'init', summary: 'session started', atMs: 100 },
          { seq: 2, phase: 'message', summary: 'ready', atMs: 200 },
        ],
      }
    );

    render(() => (
      <div>
        <ProviderIconSlot
          host={host}
          slot="provider-icon"
          props={{ provider: 'freehand' }}
        />
        <FreehandPanel
          host={host}
          target={{ type: 'agent-session', id: SESSION_ID, title: 'Session' }}
        />
      </div>
    ));

    expect(
      screen.getAllByTestId('freehand-provider-icon')[0]?.textContent
    ).toContain('FH');
    expect(await screen.findByText('timeout')).toBeTruthy();

    fireEvent.click(screen.getByTestId('freehand-probe-btn'));
    fireEvent.click(screen.getByTestId('freehand-pause-btn'));
    fireEvent.click(screen.getByTestId('freehand-cancel-btn'));
    expect(host.store.has(`control/${SESSION_ID}/probe`)).toBe(true);
    expect(host.store.has(`control/${SESSION_ID}/pause`)).toBe(true);
    expect(host.store.has(`control/${SESSION_ID}/cancel`)).toBe(true);

    fireEvent.input(screen.getByTestId('freehand-protocol-input'), {
      target: { value: '2.0' },
    });
    expect(host.settingWrites.get('acp-protocol-version')).toBe('2.0');

    fireEvent.click(screen.getByRole('tab', { name: 'tab_stream' }));
    expect(await screen.findByText('session started')).toBeTruthy();
  });

  it('validates binary, protocol version, stream limit, and diagnoses faults', async () => {
    expect(isValidFreehandExecutable('freehand')).toBe(true);
    expect(isValidFreehandExecutable('/usr/bin/env')).toBe(false);
    expect(isValidProtocolVersion('1.2')).toBe(true);
    expect(isValidProtocolVersion('bad!')).toBe(false);
    expect(clampStreamLimit(5)).toBe(10);
    expect(clampStreamLimit(999)).toBe(500);

    const badHost = makeHost(new Set(), {
      'executable-path': 'curl',
      'acp-protocol-version': 'vNext',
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
