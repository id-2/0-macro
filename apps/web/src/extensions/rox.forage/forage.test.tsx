import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { buildSnapshotDiff, DEFAULT_SNAPSHOTS, isSafeHttpsUrl } from './model';
import { ForageCiteDirectiveSlot, ForagePanel } from './views';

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
    Root: (props: { children?: JSX.Element; patch?: string }) => (
      <div data-testid="mock-diff-root" data-patch={props.patch}>
        {props.children}
      </div>
    ),
    StyleToggle: () => <span data-testid="mock-diff-toggle" />,
    Stack: () => <span data-testid="mock-diff-stack" />,
  };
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
    ProgressPill: (props: { label?: string }) => <span>{props.label}</span>,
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
      get: async () => undefined,
      set: async () => 1,
      delete: async () => {},
      list: async () => [],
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

describe('rox.forage', () => {
  it('enforces strict https:// URLs and computes snapshot diffs', () => {
    expect(isSafeHttpsUrl('https://docs.rs/serde')).toBe(true);
    expect(isSafeHttpsUrl('http://docs.rs/serde')).toBe(false);
    expect(isSafeHttpsUrl('javascript:alert(1)')).toBe(false);
    expect(isSafeHttpsUrl('https://user@example.com/serde')).toBe(false);

    const diff = buildSnapshotDiff(
      DEFAULT_SNAPSHOTS[0]!,
      DEFAULT_SNAPSHOTS[1]!
    );
    expect(diff.additions).toBe(2);
    expect(diff.deletions).toBe(2);
    expect(diff.patch).toContain('--- a/snap-101.txt');
  });

  it('renders snapshots, DiffView tab, and blocks unsafe URL in forage-cite directive', () => {
    const host = makeHost();
    render(() => (
      <div>
        <ForagePanel host={host} />
        <ForageCiteDirectiveSlot
          host={host}
          slot="message-directive"
          props={{
            name: 'forage-cite',
            attrs: {
              snapshot: 'snap-101',
              lines: '1-3',
              url: 'http://insecure.example/page',
            },
            raw: '::forage-cite{snapshot="snap-101" lines="1-3"}',
          }}
        />
      </div>
    ));

    expect(screen.getByTestId('forage-snap-snap-101')).toBeTruthy();
    expect(screen.getByTestId('forage-cite-blocked')).toBeTruthy();

    fireEvent.click(screen.getByText('tab_diff'));
    expect(screen.getByTestId('mock-diff-root')).toBeTruthy();
  });
});
