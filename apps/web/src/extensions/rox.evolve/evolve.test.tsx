import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { applyCandidateDecision, DEFAULT_EVOLVE_STATE } from './model';
import { EvolvePanel } from './views';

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
      'data-testid'?: string;
      onClick?: () => void;
    }) => (
      <button
        type="button"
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
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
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

describe('rox.evolve', () => {
  it('promotes approved candidates into wiki entries while preserving provenance', () => {
    const next = applyCandidateDecision(
      DEFAULT_EVOLVE_STATE,
      'cand-1',
      'approved'
    );
    expect(next.entries.some((e) => e.id === 'cand-1')).toBe(true);
    expect(next.candidates.find((c) => c.id === 'cand-1')?.status).toBe(
      'approved'
    );
  });

  it('switches to candidates tab and approves a queued candidate', async () => {
    render(() => <EvolvePanel host={makeHost()} />);
    expect(screen.getByTestId('evolve-wiki-list')).toBeTruthy();

    fireEvent.click(screen.getByText('tab_candidates'));
    expect(screen.getByTestId('evolve-candidates-list')).toBeTruthy();

    fireEvent.click(screen.getByTestId('evolve-approve-cand-1'));
    await Promise.resolve();
    expect(screen.getByTestId('evolve-candidate-cand-1').textContent).toContain(
      'status_approved'
    );
  });
});
