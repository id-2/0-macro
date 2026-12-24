import type { Host } from '@rox-one/extension-sdk';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import extension from './index';
import {
  addHistoryPrompt,
  addPromptTemplate,
  buildSlashRows,
  DEFAULT_PROMPT_ENTRIES,
  extractVariables,
  filterPrompts,
  substituteVariables,
  togglePromptStar,
} from './model';
import {
  getLastInsertedPrompt,
  PromptLibraryPanel,
  resetPromptLibraryRuntime,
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
  const Panel = Object.assign(box, { Header: box, Body: box });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  return {
    Card,
    Panel,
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
      type?: string;
      'aria-label'?: string;
      onInput?: (
        event: InputEvent & { currentTarget: HTMLInputElement }
      ) => void;
    }) => (
      <input
        type={props.type ?? 'text'}
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        onInput={(event) => props.onInput?.(event)}
      />
    ),
    InputGroup: box,
    TextField: box,
    Select: box,
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (value: string) => void;
      'aria-label'?: string;
    }) => (
      <div role="tablist" aria-label={props['aria-label']}>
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

function makeFakeHost(hasMessagesRead = true): Host {
  const store = new Map<string, { value: unknown; revision: number }>();
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.prompt-library',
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
      has: (cap: string) => cap === 'messages.read' && hasMessagesRead,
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
    data: {
      sessions: {
        submit: vi.fn(async () => {}),
      },
    },
  } as unknown as Host;
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
  resetPromptLibraryRuntime();
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
  resetPromptLibraryRuntime();
});

describe('rox.prompt-library model and views', () => {
  it('extracts and substitutes placeholders with unresolved tracking', () => {
    const body = 'Inspect {{area}} for {{symptom}} in {{area}}.';
    expect(extractVariables(body)).toEqual(['area', 'symptom']);
    const result = substituteVariables(body, { area: 'parser' });
    expect(result.rendered).toBe('Inspect parser for {{symptom}} in parser.');
    expect(result.unresolved).toEqual(['symptom']);
  });

  it('filters, stars, records history, and caps slash rows', () => {
    let entries = addPromptTemplate(
      DEFAULT_PROMPT_ENTRIES,
      { title: 'Release check', body: 'Check {{version}}' },
      100
    );
    expect(entries.length).toBe(DEFAULT_PROMPT_ENTRIES.length + 1);
    entries = togglePromptStar(entries, entries[0].id);
    entries = addHistoryPrompt(entries, 'Past prompt run', 200);
    expect(filterPrompts(entries, 'past', 'history')).toHaveLength(1);
    expect(buildSlashRows(entries, 'release')[0]?.insert).toEqual({
      kind: 'text',
      text: 'Check {{version}}',
    });
  });

  it('renders panel, substitutes preview variables, and inserts prompt', async () => {
    const host = makeFakeHost(true);
    render(() => <PromptLibraryPanel host={host} />);

    const input = await screen.findByLabelText(
      'aria_var_input:{"name":"target"}'
    );
    fireEvent.input(input, { target: { value: 'auth.ts' } });
    expect(screen.getByTestId('prompt-rendered-preview').textContent).toContain(
      'auth.ts'
    );
    fireEvent.click(screen.getByText('action_insert'));
    expect(getLastInsertedPrompt()).toContain('auth.ts');
  });

  it('returns empty slash rows when messages.read is revoked', async () => {
    const host = makeFakeHost(false);
    const handler = extension.handlers.querySlashPrompts as (
      h: Host,
      req: { role: 'slash'; query: string }
    ) => Promise<unknown[]>;
    expect(await handler(host, { role: 'slash', query: '' })).toEqual([]);
  });
});
