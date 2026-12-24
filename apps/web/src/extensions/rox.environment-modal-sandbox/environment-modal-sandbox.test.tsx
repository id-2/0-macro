// Web unit tests for `rox.environment-modal-sandbox`.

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
import { For, type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import module from './index';
import {
  clampIdleTimeout,
  isValidModalSecretRef,
  isValidOptionalModalSecretRef,
  type ModalSandboxRecord,
} from './model';
import rawManifest from './rox-extension.json';
import { ModalPanel } from './views';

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
      placeholder?: string;
      'aria-label'?: string;
      'data-testid'?: string;
      onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={p.value ?? ''}
        placeholder={p.placeholder}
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
    ConfirmDialog: (p: {
      open?: boolean;
      title?: string;
      body?: string;
      confirmLabel?: string;
      cancelLabel?: string;
      onConfirm?: () => void;
      onOpenChange?: (open: boolean) => void;
    }) => (
      <Show when={p.open}>
        <div role="alertdialog" data-testid="confirm-destroy-dialog">
          <span>{p.title}</span>
          <span>{p.body}</span>
          <button
            type="button"
            data-testid="confirm-destroy-accept"
            onClick={() => p.onConfirm?.()}
          >
            {p.confirmLabel}
          </button>
          <button
            type="button"
            data-testid="confirm-destroy-cancel"
            onClick={() => p.onOpenChange?.(false)}
          >
            {p.cancelLabel}
          </button>
        </div>
      </Show>
    ),
    Dropdown: pass,
    Tooltip: pass,
    HoverCard: pass,
    Badge: (p: { children?: JSX.Element; 'data-testid'?: string }) => (
      <span data-testid={p['data-testid']}>{p.children}</span>
    ),
    CountBadge: pass,
    ProgressRing: pass,
    ProgressPill: pass,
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
  initialRef = 'secret_ref:modal-prod',
  sandboxes: ModalSandboxRecord[] = []
): Host & {
  store: Map<string, unknown>;
  settingWrites: Map<string, unknown>;
  toasts: string[];
} {
  const store = new Map<string, unknown>();
  for (const box of sandboxes) {
    store.set(`sandboxes/${box.sandboxId}`, box);
  }
  const settingWrites = new Map<string, unknown>();
  const toasts: string[] = [];
  const settings = new Map<string, unknown>([
    ['modal-secret-ref', initialRef],
    ['default-image', 'debian-slim'],
    ['idle-timeout-secs', 600],
  ]);
  return {
    store,
    settingWrites,
    toasts,
    context: {
      packageId: 'rox.environment-modal-sandbox',
      version: '0.1.0',
      profileId: 'p',
      installId: 'i',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      toast: (k) => {
        toasts.push(k);
      },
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
      list: async (opts) => {
        const prefix = opts?.prefix ?? '';
        return [...store.keys()].filter((k) => k.startsWith(prefix));
      },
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

describe('rox.environment-modal-sandbox', () => {
  it('registers split panel, adapter, and both agent tools on activate', async () => {
    const testModule = {
      ...module,
      handlers: {
        ...module.handlers,
        adapterModal: async () => ({}),
        toolCreate: async () => ({ ok: true }),
        toolSnapshot: async () => ({ ok: true }),
      },
    };
    const host = createTestHost({ manifest, module: testModule });
    await host.activate();
    expect(host.registrations().panel).toBe(1);
    expect(host.registrations().executorAdapter).toBe(1);
    expect(host.registrations().agentTool).toBe(2);
    await host.deactivate();
    expect(host.state).toBe('disabled');
  });

  it('supports lifecycle actions and requires ConfirmDialog before destroying', async () => {
    const host = makeHost(
      new Set(['sessions.read', 'network.connect', 'secrets.use']),
      'secret_ref:modal-prod',
      [
        {
          sandboxId: 'sb-1',
          label: 'build-box',
          image: 'debian-slim',
          status: 'running',
          idleTimeoutSecs: 600,
          snapshots: [
            {
              snapshotId: 'snap-1',
              label: 'clean',
              createdAt: '2026-12-21T10:00:00Z',
            },
          ],
        },
      ]
    );

    render(() => <ModalPanel host={host} />);

    expect(await screen.findByTestId('modal-sandbox-sb-1')).toBeTruthy();

    fireEvent.click(screen.getByTestId('modal-stop-sb-1'));
    fireEvent.click(screen.getByTestId('modal-snapshot-sb-1'));
    fireEvent.click(screen.getByTestId('modal-restore-snap-1'));
    expect(host.store.has('actions/sb-1/stop')).toBe(true);
    expect(host.store.has('actions/sb-1/snapshot')).toBe(true);
    expect(host.store.has('actions/sb-1/restore')).toBe(true);

    // Destroy must show ConfirmDialog before removing record
    fireEvent.click(screen.getByTestId('modal-destroy-sb-1'));
    expect(screen.getByTestId('confirm-destroy-dialog')).toBeTruthy();
    expect(host.store.has('sandboxes/sb-1')).toBe(true);

    fireEvent.click(screen.getByTestId('confirm-destroy-accept'));
    await waitFor(() => {
      expect(host.store.has('actions/sb-1/destroy')).toBe(true);
      expect(host.store.has('sandboxes/sb-1')).toBe(false);
    });
  });

  it('rejects raw API keys and tokens in UI and diagnose', async () => {
    expect(isValidModalSecretRef('secret_ref:modal-prod-1')).toBe(true);
    expect(isValidModalSecretRef('ak-live-raw-key-123')).toBe(false);
    expect(isValidModalSecretRef('as-raw-secret-123')).toBe(false);
    expect(isValidModalSecretRef('sk-raw-123456')).toBe(false);
    expect(isValidModalSecretRef('Bearer token-value')).toBe(false);
    expect(isValidOptionalModalSecretRef('')).toBe(true);
    expect(clampIdleTimeout(10)).toBe(60);
    expect(clampIdleTimeout(9999)).toBe(3600);

    const host = makeHost(new Set(), 'ak-raw-secret-value');
    const issues = await module.diagnose?.(host);
    expect(issues?.map((i) => i.code)).toEqual([
      'permission_revoked',
      'permission_missing',
      'invalid_secret_ref',
    ]);

    render(() => <ModalPanel host={host} />);
    fireEvent.click(screen.getByRole('tab', { name: 'tab_config' }));
    fireEvent.input(await screen.findByTestId('modal-secret-ref-input'), {
      target: { value: 'sk-should-reject' },
    });
    expect(screen.getByTestId('modal-draft-ref-error')).toBeTruthy();
    expect(
      (screen.getByTestId('modal-save-ref-btn') as HTMLButtonElement).disabled
    ).toBe(true);
  });
});
