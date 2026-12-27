import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { countOpenBlockers, DEFAULT_FINDINGS, filterFindings } from './model';
import { AdvisorApprovalSlot, AdvisorPanel } from './views';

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
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (value: string) => void;
    }) => (
      <div>
        <For each={props.options}>
          {(opt) => (
            <button type="button" onClick={() => props.onChange?.(opt.value)}>
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    TabSelector: box,
    Dialog: box,
    ConfirmDialog: box,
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
    DiffView: {},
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

describe('rox.advisor', () => {
  it('filters findings by severity and counts open blockers', () => {
    expect(filterFindings(DEFAULT_FINDINGS, 'blocker')).toHaveLength(1);
    expect(filterFindings(DEFAULT_FINDINGS, 'concern')).toHaveLength(1);
    expect(filterFindings(DEFAULT_FINDINGS, 'note')).toHaveLength(1);
    expect(countOpenBlockers(DEFAULT_FINDINGS)).toBe(1);
  });

  it('filters via tabs, acknowledges blocker, and renders approval slot', async () => {
    const host = makeHost();
    render(() => (
      <div>
        <AdvisorPanel host={host} />
        <AdvisorApprovalSlot
          host={host}
          slot="approval-detail"
          props={{
            requestId: 'req-1',
            toolName: 'shell',
            summary: 'Run deploy script',
          }}
        />
      </div>
    ));

    expect(screen.getByTestId('advisor-blocker-badge').textContent).toContain(
      '1'
    );
    expect(screen.getByTestId('advisor-approval-slot')).toBeTruthy();

    fireEvent.click(screen.getByText('tab_blocker'));
    expect(screen.queryByTestId('advisor-item-adv-2')).toBeNull();
    expect(screen.getByTestId('advisor-item-adv-1')).toBeTruthy();

    fireEvent.click(screen.getByTestId('advisor-ack-adv-1'));
    await Promise.resolve();
    expect(screen.getByTestId('advisor-blocker-badge').textContent).toContain(
      '0'
    );
  });
});
