import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DreamPanel } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    'data-testid'?: string;
    'aria-label'?: string;
  }) => (
    <div
      class={props.class}
      data-testid={props['data-testid']}
      aria-label={props['aria-label']}
    >
      {props.children}
    </div>
  );
  const DiffView = {
    Root: (props: { children?: JSX.Element }) => (
      <div data-testid="mock-dream-diff">{props.children}</div>
    ),
    StyleToggle: () => <span />,
    Stack: () => <span />,
  };
  return {
    Card: Object.assign(box, { Header: box, Body: box, Title: box }),
    Panel: Object.assign(box, { Header: box, Toolbar: box, Body: box }),
    Surface: box,
    Button: (props: {
      children?: JSX.Element;
      disabled?: boolean;
      'data-testid'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
        data-testid={props['data-testid']}
        onClick={() => props.onClick?.()}
      >
        {props.children}
      </button>
    ),
    ButtonGroup: box,
    Input: box,
    InputGroup: box,
    TextField: box,
    Select: box,
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: box,
    TabSelector: box,
    Dialog: box,
    ConfirmDialog: (props: {
      open?: boolean;
      title?: string;
      confirmLabel?: string;
      onConfirm?: () => void;
    }) => (
      <Show when={props.open}>
        <div data-testid="mock-confirm-dialog">
          <span>{props.title}</span>
          <button
            type="button"
            data-testid="mock-confirm-button"
            onClick={() => props.onConfirm?.()}
          >
            {props.confirmLabel}
          </button>
        </div>
      </Show>
    ),
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element; 'data-testid'?: string }) => (
      <span data-testid={props['data-testid']}>{props.children}</span>
    ),
    CountBadge: box,
    ProgressRing: box,
    ProgressPill: box,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: (props: { description?: string }) => (
      <div>{props.description}</div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: box,
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel: box,
    DiffView,
    QueryChart: box,
    Kanban: box,
    Gantt: {},
    CodeMirror: box,
    LexicalMarkdown: box,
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

function makeHost(): Host {
  const store = new Map<string, unknown>();
  return {
    ui: {
      t: (key: string, params?: Record<string, string | number>) => {
        if (!params) return key;
        return Object.entries(params).reduce(
          (acc, [k, v]) => acc.replace(`{{${k}}}`, String(v)),
          key
        );
      },
      toast: vi.fn(),
      open: vi.fn(),
      confirm: vi.fn(async () => true),
      prompt: vi.fn(async () => null),
    },
    permissions: {
      has: () => true,
      request: async () => true,
      onChange: () => () => {},
    },
    storage: {
      get: async <T,>(key: string) =>
        store.has(key)
          ? { value: store.get(key) as T, revision: 1 }
          : undefined,
      set: async (key: string, value: unknown) => {
        store.set(key, value);
        return 1;
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => [...store.keys()],
    },
    settings: {
      get: () => undefined,
      set: async () => {},
      onChange: () => () => {},
    },
    data: {},
    log: { debug: vi.fn(), info: vi.fn(), warn: vi.fn(), error: vi.fn() },
  } as unknown as Host;
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.dream', () => {
  it('renders dry-run diff, applies merge, and restores backup via ConfirmDialog', async () => {
    render(() => <DreamPanel host={makeHost()} />);

    expect(screen.getByTestId('mock-dream-diff')).toBeTruthy();
    expect(screen.getByTestId('dream-status-badge').textContent).toBe(
      'status_pending_review'
    );

    fireEvent.click(screen.getByTestId('dream-apply-button'));
    await Promise.resolve();
    expect(screen.getByTestId('dream-status-badge').textContent).toBe(
      'status_applied'
    );

    fireEvent.click(screen.getByTestId('dream-restore-bkp-20261221-01'));
    expect(screen.getByTestId('mock-confirm-dialog')).toBeTruthy();

    fireEvent.click(screen.getByTestId('mock-confirm-button'));
    await Promise.resolve();
    expect(screen.getByTestId('dream-status-badge').textContent).toBe(
      'status_restored'
    );
  });
});
