import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  addChecklistItem,
  checklistKey,
  computeChecklistStats,
  removeChecklistItem,
  toggleChecklistItem,
} from './model';
import { ChecklistFooterSlot, ChecklistsPanel } from './views';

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
    Select: box,
    Checkbox: (props: {
      checked?: boolean;
      children?: JSX.Element;
      onChange?: (checked: boolean) => void;
    }) => (
      <label>
        <input
          type="checkbox"
          checked={props.checked}
          onChange={(event) => props.onChange?.(event.currentTarget.checked)}
        />
        <span>{props.children}</span>
      </label>
    ),
    ToggleSwitch: box,
    Slider: box,
    Tabs: box,
    TabSelector: box,
    Dialog: box,
    ConfirmDialog: box,
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
    ProgressRing: box,
    ProgressPill: (props: { label?: string }) => (
      <span data-testid="progress-pill">{props.label}</span>
    ),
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

function makeFakeHost(initial: Record<string, unknown> = {}): Host {
  const store = new Map<string, { value: unknown; revision: number }>(
    Object.entries(initial).map(([key, value]) => [key, { value, revision: 1 }])
  );
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.agent-checklists',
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

describe('rox.agent-checklists model and views', () => {
  it('adds, toggles, removes, and computes completion stats', () => {
    let items = addChecklistItem([], 'Run checks', 10);
    items = addChecklistItem(items, 'Update docs', 20);
    items = toggleChecklistItem(items, items[0].id, 30);
    expect(computeChecklistStats(items)).toEqual({
      done: 1,
      total: 2,
      percent: 50,
    });
    items = removeChecklistItem(items, items[1].id);
    expect(computeChecklistStats(items)).toEqual({
      done: 1,
      total: 1,
      percent: 100,
    });
  });

  it('adds and toggles items in panel and renders footer progress', async () => {
    const host = makeFakeHost({
      [checklistKey('s1')]: [
        { id: 'c1', label: 'Existing', done: true, updatedAtMs: 1 },
      ],
    });
    render(() => (
      <div>
        <ChecklistsPanel
          host={host}
          target={{ type: 'agent-session', id: 's1', title: 'Session 1' }}
        />
        <ChecklistFooterSlot
          host={host}
          slot="chat-message-footer"
          props={{ sessionId: 's1', messageId: 'm1', role: 'assistant' }}
        />
      </div>
    ));

    await screen.findByText('Existing');
    fireEvent.input(screen.getByLabelText('aria_new_item'), {
      target: { value: 'Ship check' },
    });
    fireEvent.click(screen.getByText('action_add'));
    await screen.findByText('Ship check');
    expect(screen.getByTestId('checklist-footer-slot').textContent).toContain(
      '100%'
    );
  });
});
