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
  hasParquetMagic,
  neutralizeCsvFormula,
  type ParquetSnapshot,
  validateReadOnlySql,
} from './model';
import rawManifest from './rox-extension.json';
import { ParquetViewerPanel } from './views';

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
  granted = true
): Host {
  const store = new Map<string, unknown>(Object.entries(storageEntries));
  return {
    context: {
      packageId: 'rox.parquet-viewer',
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
    data: {} as Host['data'],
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

const SAMPLE_SNAPSHOT: ParquetSnapshot = {
  documentId: 'pq-1',
  filename: 'events.parquet',
  byteSize: 2048,
  rowGroupCount: 2,
  compression: 'ZSTD',
  formatVersion: '2.6',
  tables: [
    {
      name: 'events',
      kind: 'table',
      rowCount: 2,
      columns: [
        {
          name: 'event_id',
          dataType: 'INT64',
          nullable: false,
          primaryKey: false,
        },
        { name: 'label', dataType: 'UTF8', nullable: true, primaryKey: false },
      ],
    },
  ],
  rowsByTable: {
    events: [
      [10, 'signup'],
      [20, 'upgrade'],
    ],
  },
};

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.parquet-viewer', () => {
  it('validates PAR1 magic header/footer and rejects unsafe SQL and file-scan functions', () => {
    expect(hasParquetMagic(new TextEncoder().encode('PAR1bodyPAR1'))).toBe(
      true
    );
    expect(hasParquetMagic(new TextEncoder().encode('PAR1bodyBAD!'))).toBe(
      false
    );

    expect(
      validateReadOnlySql(
        'SELECT event_id, label FROM events WHERE event_id >= 10'
      ).ok
    ).toBe(true);
    for (const bad of [
      'COPY events TO "/tmp/out.parquet"',
      'EXPORT DATABASE "/tmp/x"',
      'SELECT * FROM read_parquet("/etc/passwd")',
      'SELECT * FROM "read_csv"("/etc/passwd")',
      'DROP TABLE events',
      'PRAGMA threads=4',
      'SELECT 1; SELECT 2',
      'SELECT /* x */ * FROM events',
    ]) {
      expect(validateReadOnlySql(bad).ok).toBe(false);
    }
  });

  it('renders honest empty state, snapshot metadata, rejects writes, and neutralizes CSV exports', async () => {
    const emptyView = render(() =>
      ParquetViewerPanel({
        host: makeFakeHost({}),
        target: { type: 'document', id: 'missing', title: '' },
      })
    );
    expect((await emptyView.findByTestId('empty-state')).textContent).toContain(
      'state_no_document'
    );
    emptyView.unmount();

    const host = makeFakeHost({
      'parquet-viewer/snapshot/pq-1': SAMPLE_SNAPSHOT,
    });
    const view = render(() =>
      ParquetViewerPanel({
        host,
        target: { type: 'document', id: 'pq-1', title: 'events.parquet' },
      })
    );
    expect((await view.findByTestId('parquet-filename')).textContent).toBe(
      'events.parquet'
    );
    fireEvent.click(view.getByText('tab_schema'));
    expect(view.getByText('ZSTD')).toBeTruthy();

    fireEvent.click(view.getByText('tab_query'));
    fireEvent.input(screen.getByLabelText('label_sql_editor'), {
      target: { value: 'DELETE FROM events' },
    });
    fireEvent.click(view.getByTestId('parquet-run-query'));
    expect(
      (await view.findByTestId('parquet-query-error')).textContent
    ).toContain('DELETE');

    expect(
      executeReadOnlySelect(
        SAMPLE_SNAPSHOT,
        'SELECT label FROM events WHERE event_id = 20'
      ).rows
    ).toEqual([['upgrade']]);
    expect(neutralizeCsvFormula('+1+2')).toBe("'+1+2");
    expect(formatRowsAsCsv(['label'], [['@cmd']])).toContain(`"'@cmd"`);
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

    const issues = await mod.diagnose?.(makeFakeHost({}, false));
    expect(issues?.[0]?.code).toBe('missing_documents_read');
  });
});
