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
  formatRowsAsJson,
  hasSqliteMagic,
  MAX_PAGE_SIZE,
  MAX_PAYLOAD_BYTES,
  neutralizeCsvFormula,
  paginateWithByteCap,
  type SqliteSnapshot,
  utf8ByteLength,
  validateReadOnlySql,
} from './model';
import rawManifest from './rox-extension.json';
import { SqliteViewerPanel } from './views';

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
  const cardStub = Object.assign(box, {
    Header: box,
    Body: box,
    Footer: box,
  });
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
      packageId: 'rox.sqlite-viewer',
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

const SAMPLE_SNAPSHOT: SqliteSnapshot = {
  documentId: 'db-1',
  filename: 'app.sqlite',
  byteSize: 4096,
  pageSize: 4096,
  encoding: 'UTF-8',
  schemaVersion: 3,
  tables: [
    {
      name: 'users',
      kind: 'table',
      rowCount: 2,
      columns: [
        { name: 'id', dataType: 'INTEGER', nullable: false, primaryKey: true },
        { name: 'name', dataType: 'TEXT', nullable: false, primaryKey: false },
      ],
    },
  ],
  rowsByTable: {
    users: [
      [1, 'Alice'],
      [2, '=SUM(A1:A2)'],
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

describe('rox.sqlite-viewer', () => {
  it('enforces strict read-only SQL validation and detects SQLite magic bytes', () => {
    expect(validateReadOnlySql('SELECT id, name FROM users LIMIT 10').ok).toBe(
      true
    );
    expect(
      validateReadOnlySql("SELECT * FROM users WHERE note = 'DROP TABLE x'").ok
    ).toBe(true);
    for (const bad of [
      'INSERT INTO users VALUES (1)',
      'UPDATE users SET name = "x"',
      'DELETE FROM users',
      'DROP TABLE users',
      'ALTER TABLE users ADD COLUMN x INT',
      'CREATE TABLE evil (id INT)',
      'TRUNCATE TABLE users',
      'PRAGMA table_info(users)',
      'ATTACH DATABASE "x" AS y',
      'DETACH DATABASE y',
      'COPY users TO "/tmp/x"',
      'GRANT ALL ON users TO public',
      'REVOKE ALL ON users FROM public',
      'SELECT 1; DROP TABLE users',
      'SELECT 1 -- comment',
      'SEL/*bypass*/ECT * FROM users',
      'WITH d AS (DELETE FROM users) SELECT * FROM d',
    ]) {
      expect(validateReadOnlySql(bad).ok).toBe(false);
    }

    const header = new TextEncoder().encode('SQLite format 3\0extra');
    expect(hasSqliteMagic(header)).toBe(true);
    expect(hasSqliteMagic(new TextEncoder().encode('not sqlite'))).toBe(false);
  });

  it('bounds pagination rows and bytes and neutralizes CSV formula injection', () => {
    const manyRows = Array.from({ length: 700 }, (_, i) => [
      i,
      'x'.repeat(300),
    ]);
    const capped = paginateWithByteCap(['id', 'payload'], manyRows, 9999, 0);
    expect(capped.limit).toBe(MAX_PAGE_SIZE);
    expect(capped.truncatedByBytes).toBe(true);
    expect(utf8ByteLength(JSON.stringify(capped))).toBeLessThanOrEqual(
      MAX_PAYLOAD_BYTES
    );

    expect(neutralizeCsvFormula('=SUM(A1)')).toBe("'=SUM(A1)");
    expect(neutralizeCsvFormula('  +1+1')).toBe("'  +1+1");
    expect(neutralizeCsvFormula('@cmd')).toBe("'@cmd");
    const csv = formatRowsAsCsv(['id', 'formula'], [[1, '=CMD()']]);
    expect(csv).toContain(`"'=CMD()"`);
    const json = formatRowsAsJson(['id', 'name'], [[1, 'Alice']]);
    expect(JSON.parse(json)).toEqual([{ id: 1, name: 'Alice' }]);
  });

  it('renders empty state when unbound, rejects mutating SQL in view, and executes read-only SELECT', async () => {
    const emptyHost = makeFakeHost({});
    const emptyView = render(() =>
      SqliteViewerPanel({
        host: emptyHost,
        target: { type: 'document', id: 'none', title: '' },
      })
    );
    expect((await emptyView.findByTestId('empty-state')).textContent).toContain(
      'state_no_document'
    );
    emptyView.unmount();

    const snapHost = makeFakeHost({
      'sqlite-viewer/snapshot/db-1': SAMPLE_SNAPSHOT,
    });
    const view = render(() =>
      SqliteViewerPanel({
        host: snapHost,
        target: { type: 'document', id: 'db-1', title: 'app.sqlite' },
      })
    );
    expect((await view.findByTestId('sqlite-filename')).textContent).toBe(
      'app.sqlite'
    );
    expect(view.getByText('Alice')).toBeTruthy();

    fireEvent.click(view.getByText('tab_query'));
    fireEvent.input(screen.getByLabelText('label_sql_editor'), {
      target: { value: 'DROP TABLE users' },
    });
    fireEvent.click(view.getByTestId('sqlite-run-query'));
    expect(
      (await view.findByTestId('sqlite-query-error')).textContent
    ).toContain('DROP');

    const res = executeReadOnlySelect(
      SAMPLE_SNAPSHOT,
      'SELECT name FROM users WHERE id = 1'
    );
    expect(res.status).toBe('ok');
    expect(res.rows).toEqual([['Alice']]);
  });

  it('activates, diagnoses missing permissions, and cleans up listeners cleanly', async () => {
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
    expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(true);

    const noPerm = makeFakeHost({}, false);
    const issues = await mod.diagnose?.(noPerm);
    expect(
      issues?.some((issue) => issue.code === 'missing_documents_read')
    ).toBe(true);
  });
});
