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
  formatRowsAsCsv,
  hasPgDumpMagic,
  parsePlainSqlDump,
  validateReadOnlySql,
} from './model';
import rawManifest from './rox-extension.json';
import { PostgresViewerPanel } from './views';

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
      packageId: 'rox.postgres-viewer',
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
          title: `${id}.sql`,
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

const SAMPLE_DUMP = `-- PostgreSQL database dump
-- Dumped from database version 16.4
CREATE TABLE public.accounts (
  id bigint PRIMARY KEY,
  email character varying(255) NOT NULL,
  balance numeric(12,2) DEFAULT 0
);`;

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.postgres-viewer', () => {
  it('detects PGDMP archive header and parses CREATE TABLE schemas read-only', () => {
    expect(hasPgDumpMagic(new TextEncoder().encode('PGDMP\x01\x0e'))).toBe(
      true
    );
    expect(hasPgDumpMagic(new TextEncoder().encode('SELECT 1'))).toBe(false);

    const snap = parsePlainSqlDump('dump-1', 'backup.sql', SAMPLE_DUMP);
    expect(snap.dumpFormat).toBe('plain-sql');
    expect(snap.pgVersion).toBe('16.4');
    expect(snap.tables).toHaveLength(1);
    const tbl = snap.tables[0]!;
    expect(tbl.schemaName).toBe('public');
    expect(tbl.name).toBe('accounts');
    expect(tbl.columns[0]?.primaryKey).toBe(true);
    expect(tbl.columns[1]?.nullable).toBe(false);
    expect(tbl.columns[2]?.defaultValue).toBe('0');

    expect(formatRowsAsCsv(['email'], [['=CMD()']])).toContain(`"'=CMD()"`);
  });

  it('blocks PostgreSQL-specific dangerous SQL, dollar quotes, and psql meta-commands', () => {
    expect(
      validateReadOnlySql('SELECT id, email FROM public.accounts LIMIT 10').ok
    ).toBe(true);
    for (const bad of [
      'COPY accounts TO "/tmp/x.csv"',
      '\\copy accounts TO /tmp/x.csv',
      'DO $$ BEGIN PERFORM 1; END $$',
      'SELECT pg_read_file("/etc/passwd")',
      'SELECT "pg_execute_server_program"("id")',
      'SELECT lo_export(1, "/tmp/x")',
      'GRANT ALL ON accounts TO public',
      'REVOKE ALL ON accounts FROM public',
      'DROP TABLE public.accounts',
      'SELECT 1; DELETE FROM accounts',
      'SELECT 1 -- comment',
      'SELECT /* bypass */ 1',
    ]) {
      expect(validateReadOnlySql(bad).ok).toBe(false);
    }
  });

  it('renders honest empty state, parsed schema from host document, and query rejection', async () => {
    const emptyView = render(() =>
      PostgresViewerPanel({
        host: makeFakeHost({}, {}),
        target: { type: 'document', id: 'none', title: 'none.sql' },
      })
    );
    expect((await emptyView.findByTestId('empty-state')).textContent).toContain(
      'state_no_document'
    );
    emptyView.unmount();

    const view = render(() =>
      PostgresViewerPanel({
        host: makeFakeHost({}, { 'dump-1': SAMPLE_DUMP }),
        target: { type: 'document', id: 'dump-1', title: 'backup.sql' },
      })
    );
    expect((await view.findByTestId('postgres-filename')).textContent).toBe(
      'dump-1.sql'
    );
    expect(view.getByText('16.4')).toBeTruthy();

    fireEvent.click(view.getByText('tab_query'));
    fireEvent.input(screen.getByLabelText('label_sql_editor'), {
      target: { value: 'COPY accounts TO "/tmp/out"' },
    });
    fireEvent.click(view.getByTestId('postgres-run-query'));
    expect(
      (await view.findByTestId('postgres-query-error')).textContent
    ).toContain('COPY');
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
