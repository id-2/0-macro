import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { bestKeptValue, buildHarvestSummary, DEFAULT_STUDY } from './model';
import { StudyPanel } from './views';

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
    Tabs: box,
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
    QueryChart: (props: { data?: { title?: string } }) => (
      <div data-testid="mock-query-chart">{props.data?.title}</div>
    ),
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
      t: (key: string) => key,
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

describe('rox.autoresearch', () => {
  it('computes best kept value and builds a PR harvest summary', () => {
    expect(bestKeptValue(DEFAULT_STUDY)).toBe(312);
    const summary = buildHarvestSummary(DEFAULT_STUDY);
    expect(summary).toContain('420 -> 312 ms');
    expect(summary).toContain('Lazy load locale bundles');
    expect(summary).not.toContain('Inline icon sprites');
  });

  it('pauses study, renders QueryChart, and displays harvest summary', async () => {
    render(() => <StudyPanel host={makeHost()} />);

    expect(screen.getByTestId('mock-query-chart').textContent).toBe(
      'chart_title'
    );
    expect(screen.getByTestId('study-status-badge').textContent).toBe(
      'status_running'
    );

    fireEvent.click(screen.getByTestId('study-toggle-status'));
    await Promise.resolve();
    expect(screen.getByTestId('study-status-badge').textContent).toBe(
      'status_paused'
    );

    fireEvent.click(screen.getByTestId('study-harvest-button'));
    expect(screen.getByTestId('study-harvest-summary').textContent).toContain(
      'Preconnect API origin'
    );
  });
});
