import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { analyzePrompt, refinePrompt } from './model';
import {
  getLastAppliedRewrite,
  PromptsmithAccessoryView,
  resetPromptsmithRuntime,
} from './views';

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
  const DiffView = {
    Root: (props: { patch?: string; children?: JSX.Element }) => (
      <pre data-testid="diff-root" data-patch={props.patch}>
        {props.patch}
        {props.children}
      </pre>
    ),
    StyleToggle: () => <span data-testid="diff-toggle" />,
    Stack: () => <span data-testid="diff-stack" />,
  };
  return {
    Card,
    Panel: box,
    Surface: box,
    Button: (props: {
      children?: JSX.Element;
      disabled?: boolean;
      onClick?: () => void;
    }) => (
      <button
        type="button"
        disabled={props.disabled}
        onClick={() => props.onClick?.()}
      >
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

function makeFakeHost(): Host {
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.promptsmith',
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
      get: async () => undefined,
      set: async () => ({ revision: 1 }),
      delete: async () => {},
      list: async () => [],
    },
    permissions: {
      has: (cap: string) => cap === 'messages.read',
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
  resetPromptsmithRuntime();
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
  resetPromptsmithRuntime();
});

describe('rox.promptsmith model and accessory view', () => {
  it('flags vague verbs, missing acceptance criteria, and ambiguous scope', () => {
    const hints = analyzePrompt('please just improve this somehow');
    const codes = hints.map((h) => h.code);
    expect(codes).toContain('vague_verb');
    expect(codes).toContain('missing_acceptance');
    expect(codes).toContain('ambiguous_scope');
  });

  it('builds a unified diff for rewritten prompts', () => {
    const result = refinePrompt('please fix it in src/auth.ts', 'strict');
    expect(result.patch).toContain('--- a/prompt.md');
    expect(result.patch).toContain('+++ b/prompt.md');
    expect(result.additions).toBeGreaterThan(0);
    expect(result.deletions).toBe(1);
  });

  it('renders DiffView preview and applies rewrite', () => {
    const host = makeFakeHost();
    render(() => (
      <PromptsmithAccessoryView
        host={host}
        slot="composer-accessory"
        props={{ sessionId: 's1' }}
      />
    ));

    fireEvent.click(screen.getByText('action_open'));
    fireEvent.input(screen.getByLabelText('aria_draft_input'), {
      target: { value: 'make it work maybe' },
    });
    expect(screen.getByTestId('diff-root').textContent).toContain(
      '## Objective'
    );
    fireEvent.click(screen.getByText('action_apply'));
    expect(getLastAppliedRewrite()).toContain('## Acceptance criteria');
  });
});
