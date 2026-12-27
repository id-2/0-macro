import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  createGroup,
  DEFAULT_AUTOMATION_GROUPS,
  moveAutomationItem,
  renameGroup,
  setGroupState,
} from './model';
import { AutomationGroupsPanel } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    role?: string;
    'data-testid'?: string;
  }) => (
    <div
      class={props.class}
      role={props.role as JSX.AriaAttributes['role']}
      data-testid={props['data-testid']}
    >
      {props.children}
    </div>
  );
  const Panel = Object.assign(box, { Header: box, Body: box });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  const Select = Object.assign(
    (props: {
      options?: Array<{ value: string; label: string }>;
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(event) => {
          const opt =
            props.options?.find(
              (item) => item.value === event.currentTarget.value
            ) ?? null;
          props.onChange?.(opt);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    { Trigger: box, Value: box, Icon: box, Content: box, Listbox: box }
  );
  return {
    Card,
    Panel,
    Surface: box,
    Button: (props: { children?: JSX.Element; onClick?: () => void }) => (
      <button type="button" onClick={() => props.onClick?.()}>
        {props.children}
      </button>
    ),
    ButtonGroup: box,
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      onInput?: (
        event: InputEvent & { currentTarget: HTMLInputElement }
      ) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        onInput={(event) => props.onInput?.(event)}
      />
    ),
    InputGroup: box,
    TextField: box,
    Select,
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
        <div role="dialog">
          <span>{props.title}</span>
          <button type="button" onClick={() => props.onConfirm?.()}>
            {props.confirmLabel}
          </button>
        </div>
      </Show>
    ),
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
    ProgressRing: box,
    ProgressPill: box,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: (props: { title?: string; children?: JSX.Element }) => (
      <div>
        <span>{props.title}</span>
        {props.children}
      </div>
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

function makeFakeHost(): Host {
  const store = new Map<string, { value: unknown; revision: number }>();
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.automation-groups',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: controller.signal,
    },
    settings: {
      get: () => undefined as never,
      set: async () => {},
      onChange: () => () => {},
    },
    storage: {
      get: async <T,>(key: string) =>
        store.get(key) as { value: T; revision: number } | undefined,
      set: async (key: string, value: unknown) => {
        const revision = (store.get(key)?.revision ?? 0) + 1;
        store.set(key, { value, revision });
        return { revision };
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => Array.from(store.keys()),
    },
    permissions: {
      has: () => true,
      onChange: () => () => {},
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key: string, values?: Record<string, string | number>) =>
        values ? `${key}:${JSON.stringify(values)}` : key,
      openBeside: vi.fn(async () => {}),
    },
  } as unknown as Host;
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.automation-groups model and panel', () => {
  it('creates, renames, moves items, and toggles group state', () => {
    let groups = createGroup(DEFAULT_AUTOMATION_GROUPS, 'Weekly', 100);
    expect(groups).toHaveLength(3);
    groups = renameGroup(groups, groups[2].id, 'Weekly audits');
    expect(groups[2].name).toBe('Weekly audits');
    groups = moveAutomationItem(groups, 'auto-digest', groups[2].id);
    expect(groups[2].items.map((i) => i.id)).toEqual(['auto-digest']);
    groups = setGroupState(groups, groups[2].id, 'paused');
    expect(groups[2].items[0].state).toBe('paused');
  });

  it('creates group and confirms batch run in panel', async () => {
    const host = makeFakeHost();
    render(() => <AutomationGroupsPanel host={host} />);

    fireEvent.input(screen.getByLabelText('aria_new_group_name'), {
      target: { value: 'Nightly' },
    });
    fireEvent.click(screen.getByText('action_create_group'));
    expect((await screen.findAllByText('Nightly')).length).toBeGreaterThan(0);

    fireEvent.click(screen.getAllByText('action_run_all')[0]);
    fireEvent.click(screen.getByText('action_confirm_run_all'));
    await screen.findByText('status_group_ran:{"name":"Daily ops"}');
  });
});
