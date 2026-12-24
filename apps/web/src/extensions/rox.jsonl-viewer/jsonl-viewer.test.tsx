import type { ExtensionManifest, Host } from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod, { activeListenerCount } from './index';
import {
  executeReadOnlySelect,
  formatRowsAsCsv,
  parseJsonlText,
  validateReadOnlySql,
} from './model';
import rawManifest from './rox-extension.json';
import { JsonlViewerPanel } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    role?: string;
    'aria-label'?: string;
    'data-testid'?: string;
  }) => (
    <div
      class={props.class}
      role={props.role as JSX.AriaAttributes['role']}
      aria-label={props['aria-label']}
      data-testid={props['data-testid']}
    >
      {props.children}
    </div>
  );
  const splitStub = Object.assign(box, {
    Root: box,
    Header: box,
    Toolbar: box,
    Body: box,
    Footer: box,
  });
  const cardStub = Object.assign(box, { Header: box, Body: box, Footer: box });
  return {
    Card: cardStub,
    Panel: box,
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
    Input: (props: {
      value?: string;
      placeholder?: string;
      'aria-label'?: string;
      onInput?: (e: InputEvent & { currentTarget: HTMLInputElement }) => void;
    }) => (
      <input
        value={props.value ?? ''}
        placeholder={props.placeholder}
        aria-label={props['aria-label']}
        onInput={(e) => props.onInput?.(e)}
      />
    ),
    InputGroup: box,
    TextField: box,
    Select: (props: {
      options?: readonly { value: string; label: string }[];
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(e) => {
          const found =
            props.options?.find((opt) => opt.value === e.currentTarget.value) ??
            null;
          props.onChange?.(found);
        }}
      >
        <For each={props.options}>
          {(opt) => <option value={opt.value}>{opt.label}</option>}
        </For>
      </select>
    ),
    Checkbox: box,
    ToggleSwitch: box,
    Slider: box,
    Tabs: (props: {
      options?: readonly { value: string; label: string }[];
      onChange?: (val: string) => void;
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
    EmptyStatePanel: (props: { title?: string; description?: string }) => (
      <div data-testid="empty-state">
        <span>{props.title}</span>
        <span>{props.description}</span>
      </div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: box,
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel: splitStub,
    DiffView: {},
    QueryChart: box,
    Kanban: box,
    Gantt: {},
    CodeMirror: (props: {
      text?: string;
      'aria-label'?: string;
      onTextChange?: (next: string) => void;
    }) => (
      <textarea
        aria-label={props['aria-label']}
        value={props.text ?? ''}
        onInput={(e) => props.onTextChange?.(e.currentTarget.value)}
      />
    ),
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

function makeFakeHost(
  storageEntries: Record<string, unknown>,
  docs: Record<string, string> = {},
  granted = true
): Host {
  const store = new Map<string, unknown>(Object.entries(storageEntries));
  return {
    context: {
      packageId: 'rox.jsonl-viewer',
      version: '0.1.0',
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      open: async () => {},
      openBeside: async () => {},
      toast: () => {},
      t: (k, vals) => (vals ? `${k}:${Object.values(vals).join(',')}` : k),
    },
    data: {
      documents: {
        read: async (id: string) => ({
          documentId: id,
          title: `${id}.jsonl`,
          markdown: docs[id] ?? '',
          revision: '1',
        }),
      },
    } as Host['data'],
    storage: {
      get: async <T,>(k: string) =>
        store.has(k) ? { value: store.get(k) as T, revision: 1 } : undefined,
      set: async (k, v) => {
        store.set(k, v);
        return { revision: 2 };
      },
      delete: async (k) => {
        store.delete(k);
      },
      list: async ({ prefix = '' } = {}) =>
        [...store.keys()].filter((k) => k.startsWith(prefix)),
    },
    permissions: { has: () => granted, onChange: () => () => {} },
    settings: {
      get: () => 50 as never,
      set: async () => {},
      onChange: () => () => {},
    },
    log: { info: () => {}, warn: () => {}, error: () => {} },
  };
}

const SAMPLE_NDJSON = [
  '{"id": 1, "event": "open", "score": 10}',
  '{not valid json',
  '{"id": 2, "event": "=SUM(A1)", "score": null}',
].join('\n');

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.jsonl-viewer', () => {
  it('parses real NDJSON lines, flags malformed lines, and infers nullable types', () => {
    const snap = parseJsonlText('log-1', 'events.jsonl', SAMPLE_NDJSON);
    expect(snap.lineCount).toBe(3);
    expect(snap.validLineCount).toBe(2);
    expect(snap.malformedLineCount).toBe(1);
    expect(snap.malformedLineNumbers).toEqual([2]);
    const scoreCol = snap.tables[0]!.columns.find((c) => c.name === 'score')!;
    expect(scoreCol.dataType).toBe('number');
    expect(scoreCol.nullable).toBe(true);
    expect(scoreCol.stats?.nullCount).toBe(1);

    const out = executeReadOnlySelect(
      snap,
      'SELECT event FROM records WHERE id = 1'
    );
    expect(out.status).toBe('ok');
    expect(out.rows).toEqual([['open']]);

    expect(formatRowsAsCsv(['event'], [['=SUM(A1)']])).toContain(`"'=SUM(A1)"`);
  });

  it('rejects mutating SQL, comments, file-load functions, and semicolons', () => {
    for (const bad of [
      'DROP TABLE records',
      'INSERT INTO records VALUES (1)',
      'SELECT * FROM read_ndjson("/etc/passwd")',
      'SELECT 1; DELETE FROM records',
      'SELECT 1 -- comment',
      'SELECT /* bypass */ * FROM records',
    ]) {
      expect(validateReadOnlySql(bad).ok).toBe(false);
    }
  });

  it('loads JSONL from host documents, displays malformed badge, and handles empty state', async () => {
    const emptyView = render(() =>
      JsonlViewerPanel({
        host: makeFakeHost({}, {}),
        target: { type: 'document', id: 'empty', title: 'empty.jsonl' },
      })
    );
    expect((await emptyView.findByTestId('empty-state')).textContent).toContain(
      'state_no_document'
    );
    emptyView.unmount();

    const view = render(() =>
      JsonlViewerPanel({
        host: makeFakeHost({}, { 'log-1': SAMPLE_NDJSON }),
        target: { type: 'document', id: 'log-1', title: 'log-1.jsonl' },
      })
    );
    expect(
      (await view.findByTestId('jsonl-malformed-badge')).textContent
    ).toContain('1');
    fireEvent.click(view.getByText('tab_query'));
    fireEvent.input(screen.getByLabelText('label_sql_editor'), {
      target: { value: 'UPDATE records SET id = 9' },
    });
    fireEvent.click(view.getByTestId('jsonl-run-query'));
    expect(
      (await view.findByTestId('jsonl-query-error')).textContent
    ).toContain('UPDATE');
  });

  it('activates, diagnoses missing permissions, and cleans up', async () => {
    const manifest = rawManifest as unknown as ExtensionManifest;
    const webManifest: ExtensionManifest = {
      ...manifest,
      contributions: manifest.contributions.filter(
        (c) => c.kind !== 'agentTool'
      ),
    };
    const th = createTestHost({
      manifest: webManifest,
      module: mod,
      granted: ['documents.read'],
    });
    await th.activate();
    expect(activeListenerCount()).toBe(1);
    await th.deactivate();
    expect(activeListenerCount()).toBe(0);

    const issues = await mod.diagnose?.(makeFakeHost({}, {}, false));
    expect(issues?.[0]?.code).toBe('missing_documents_read');
  });
});
