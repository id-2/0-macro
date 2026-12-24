import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  DEFAULT_FACTORY_STATE,
  filterFactoryTasks,
  groupTasksByRole,
} from './model';
import { FactoryPanel } from './views';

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
  const Kanban = Object.assign(box, {
    Lane: box,
    Card: box,
    Handle: box,
    CardInsertion: box,
  });
  return {
    Card: Object.assign(box, { Header: box, Body: box, Title: box }),
    Panel: Object.assign(box, { Header: box, Toolbar: box, Body: box }),
    Surface: box,
    Button: (props: { children?: JSX.Element; onClick?: () => void }) => (
      <button type="button" onClick={() => props.onClick?.()}>
        {props.children}
      </button>
    ),
    ButtonGroup: box,
    Input: box,
    InputGroup: box,
    TextField: box,
    Select: box,
    Checkbox: box,
    ToggleSwitch: (props: {
      checked?: boolean;
      label?: string;
      'aria-label'?: string;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          aria-label={props['aria-label']}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.label}</span>
      </label>
    ),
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
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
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
    Kanban,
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

describe('rox.factory', () => {
  it('groups tasks across all six specialist roles and filters blocked items', () => {
    const lanes = groupTasksByRole(DEFAULT_FACTORY_STATE.tasks);
    expect(lanes.planner).toHaveLength(1);
    expect(lanes.builder).toHaveLength(1);
    expect(lanes.qa).toHaveLength(1);
    expect(lanes.designer).toHaveLength(1);
    expect(lanes.reviewer).toHaveLength(1);
    expect(lanes.security).toHaveLength(1);

    const blocked = filterFactoryTasks(DEFAULT_FACTORY_STATE.tasks, true);
    expect(blocked.map((t) => t.id)).toEqual(['FAC-103', 'FAC-106']);
  });

  it('filters blocked tasks and switches to PR verdict log', () => {
    render(() => <FactoryPanel host={makeHost()} />);

    expect(screen.getByTestId('factory-kanban-board')).toBeTruthy();
    expect(screen.getByText('FAC-101')).toBeTruthy();

    fireEvent.click(screen.getByLabelText('aria_blocked_filter'));
    expect(screen.queryByText('FAC-101')).toBeNull();
    expect(screen.getByText('FAC-103')).toBeTruthy();

    fireEvent.click(screen.getByText('tab_verdicts'));
    expect(screen.getByTestId('factory-verdict-log')).toBeTruthy();
    expect(screen.getByText('PR-418')).toBeTruthy();
  });
});
