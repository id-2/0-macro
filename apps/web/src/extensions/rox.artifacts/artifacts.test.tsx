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
  ARTIFACTS_STORAGE_KEY,
  filterArtifacts,
  registerArtifact,
  validateHttpsArtifactUrl,
} from './model';
import { ArtifactsMetaSlot, ArtifactsPanel } from './views';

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
    Select,
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: (props: {
      options?: Array<{ value: string; label: string }>;
      onChange?: (value: string) => void;
    }) => (
      <div role="tablist">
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

function makeFakeHost(initial: unknown[] = []): Host {
  const store = new Map<string, { value: unknown; revision: number }>([
    [ARTIFACTS_STORAGE_KEY, { value: initial, revision: 1 }],
  ]);
  const controller = new AbortController();
  return {
    context: {
      packageId: 'rox.artifacts',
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
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.artifacts model and views', () => {
  it('enforces strict https-only URL validation', () => {
    expect(validateHttpsArtifactUrl('https://docs.example.com/q4')).toBe(
      'https://docs.example.com/q4'
    );
    expect(validateHttpsArtifactUrl('http://insecure.example.com')).toBeNull();
    expect(validateHttpsArtifactUrl('javascript:alert(1)')).toBeNull();
    expect(validateHttpsArtifactUrl('data:text/html,hi')).toBeNull();
  });

  it('rejects non-https entries and filters by kind and query', () => {
    const blocked = registerArtifact(
      [],
      {
        title: 'Bad',
        kind: 'report',
        version: 'v1',
        url: 'http://bad.example',
        scopeId: 's1',
      },
      1
    );
    expect(blocked).toEqual({ ok: false, reasonKey: 'error_https_only' });
    const ok = registerArtifact(
      [],
      {
        title: 'Q4 Report',
        kind: 'report',
        version: 'v2',
        url: 'https://example.com/q4',
        scopeId: 's1',
      },
      2
    );
    expect(ok.ok).toBe(true);
    if (!ok.ok) return;
    expect(filterArtifacts(ok.items, 'q4', 'report')).toHaveLength(1);
    expect(filterArtifacts(ok.items, 'q4', 'deck')).toHaveLength(0);
  });

  it('blocks unsafe URL in panel and renders message metadata badge', async () => {
    const host = makeFakeHost([
      {
        id: 'a1',
        title: 'Existing Spec',
        kind: 'spec',
        version: 'v1',
        url: 'https://example.com/spec',
        scopeId: 's1',
        publishedAtMs: 1,
      },
    ]);
    render(() => (
      <div>
        <ArtifactsPanel
          host={host}
          target={{ type: 'agent-session', id: 's1', title: 'S1' }}
        />
        <ArtifactsMetaSlot
          host={host}
          slot="chat-message-meta"
          props={{
            conversation: 'agent',
            conversationId: 's1',
            messageId: 'm1',
          }}
        />
      </div>
    ));

    await screen.findByText('Existing Spec');
    await screen.findByTestId('artifacts-meta-badge');

    fireEvent.input(screen.getByLabelText('aria_artifact_title'), {
      target: { value: 'Unsafe link' },
    });
    fireEvent.input(screen.getByLabelText('aria_artifact_url'), {
      target: { value: 'http://unsafe.example' },
    });
    fireEvent.click(screen.getByText('action_publish'));
    await screen.findByText('error_https_only');
    expect(screen.queryByText('Unsafe link')).toBeNull();
  });
});
