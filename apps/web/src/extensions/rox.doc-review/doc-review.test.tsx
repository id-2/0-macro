import {
  ExtensionError,
  type ExtensionManifest,
  type Host,
} from '@rox-one/extension-sdk/testing';
import {
  type ExtensionUiKit,
  registerExtensionUiKit,
  resetExtensionUiKit,
} from '@rox-one/extension-sdk/ui';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createContext, For, type JSX, useContext } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import enDocReview from '../../lib/i18n/locales/en/extDocReview';
import mod from './index';
import {
  addComment,
  DocReviewError,
  detectDocumentFormat,
  exportReviewSummary,
  filterComments,
  formatAnchorLabel,
  isSafeImportPath,
  loadReviewThread,
  parseAnchorInput,
  replyToComment,
  setCommentStatus,
  validateAndImportBundle,
} from './model';
import manifest from './rox-extension.json';
import { DocReviewAction, DocReviewPanel } from './views';

function makeTestKit(): ExtensionUiKit {
  const TextFieldCtx = createContext<{
    value: () => string;
    onChange?: (v: string) => void;
  }>({ value: () => '' });
  const SelectCtx = createContext<{
    options: () => readonly { value: string; label: string }[];
    value: () => string;
    onChange?: (opt: { value: string; label: string } | null) => void;
    label: () => string | undefined;
  }>({ options: () => [], value: () => '', label: () => undefined });

  const makeBox =
    () =>
    (props: {
      children?: JSX.Element;
      class?: string;
      'data-testid'?: string;
      'data-status'?: string;
      'data-ext-panel'?: string;
    }) => (
      <div
        class={props.class}
        data-testid={props['data-testid']}
        data-status={props['data-status']}
        data-ext-panel={props['data-ext-panel']}
      >
        {props.children}
      </div>
    );

  const Panel = Object.assign(makeBox(), {
    Header: makeBox(),
    Toolbar: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const Card = Object.assign(makeBox(), {
    Header: makeBox(),
    Body: makeBox(),
    Footer: makeBox(),
  });
  const TextField = Object.assign(
    (props: {
      value?: string;
      onChange?: (v: string) => void;
      children?: JSX.Element;
    }) => (
      <TextFieldCtx.Provider
        value={{ value: () => props.value ?? '', onChange: props.onChange }}
      >
        <div>{props.children}</div>
      </TextFieldCtx.Provider>
    ),
    {
      Label: (props: { children?: JSX.Element }) => (
        <span>{props.children}</span>
      ),
      Input: (props: { 'data-testid'?: string; placeholder?: string }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <input
            type="text"
            placeholder={props.placeholder}
            data-testid={props['data-testid']}
            value={ctx.value()}
            onInput={(e) => ctx.onChange?.(e.currentTarget.value)}
          />
        );
      },
      TextArea: (props: {
        'data-testid'?: string;
        placeholder?: string;
        rows?: number;
      }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <textarea
            rows={props.rows}
            placeholder={props.placeholder}
            data-testid={props['data-testid']}
            value={ctx.value()}
            onInput={(e) => ctx.onChange?.(e.currentTarget.value)}
          />
        );
      },
    }
  );
  const Select = Object.assign(
    (props: {
      options?: readonly { value: string; label: string }[];
      value?: { value: string; label: string };
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
      children?: JSX.Element;
    }) => (
      <SelectCtx.Provider
        value={{
          options: () => props.options ?? [],
          value: () => props.value?.value ?? '',
          onChange: props.onChange,
          label: () => props['aria-label'],
        }}
      >
        <div>{props.children}</div>
      </SelectCtx.Provider>
    ),
    {
      Trigger: (props: { children?: JSX.Element }) => (
        <div>{props.children}</div>
      ),
      Value: () => null,
      Icon: () => null,
      Content: (props: { children?: JSX.Element }) => (
        <div>{props.children}</div>
      ),
      Listbox: () => {
        const ctx = useContext(SelectCtx);
        return (
          <select
            aria-label={ctx.label()}
            value={ctx.value()}
            onChange={(e) => {
              const found =
                ctx.options().find((o) => o.value === e.currentTarget.value) ??
                null;
              ctx.onChange?.(found);
            }}
          >
            <For each={ctx.options()}>
              {(opt) => <option value={opt.value}>{opt.label}</option>}
            </For>
          </select>
        );
      },
    }
  );

  return {
    Card,
    Panel,
    Surface: makeBox(),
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
    ButtonGroup: makeBox(),
    Input: () => <input />,
    InputGroup: makeBox(),
    TextField,
    Select,
    Checkbox: () => <input type="checkbox" />,
    ToggleSwitch: () => <input type="checkbox" />,
    Slider: () => <input type="range" />,
    Tabs: (props: {
      options: readonly { value: string; label: string }[];
      value?: string;
      'aria-label'?: string;
      onChange: (value: string) => void;
    }) => (
      <div role="tablist" aria-label={props['aria-label']}>
        <For each={props.options}>
          {(opt) => (
            <button
              type="button"
              role="tab"
              aria-selected={props.value === opt.value}
              onClick={() => props.onChange(opt.value)}
            >
              {opt.label}
            </button>
          )}
        </For>
      </div>
    ),
    TabSelector: makeBox(),
    Dialog: makeBox(),
    ConfirmDialog: makeBox(),
    Dropdown: makeBox(),
    Tooltip: makeBox(),
    HoverCard: makeBox(),
    Badge: (props: { children?: JSX.Element }) => <span>{props.children}</span>,
    CountBadge: (props: { count?: number }) => <span>{props.count ?? 0}</span>,
    ProgressRing: makeBox(),
    ProgressPill: makeBox(),
    Spinner: makeBox(),
    Skeleton: {},
    EmptyStatePanel: (props: {
      title?: string;
      description?: JSX.Element;
      children?: JSX.Element;
    }) => (
      <div>
        <h4>{props.title}</h4>
        <p>{props.description}</p>
        {props.children}
      </div>
    ),
    FileTree: {},
    ColorPicker: {},
    DatePicker: makeBox(),
    CommandMenuShell: makeBox(),
    ViewShell: makeBox(),
    SplitPanel: makeBox(),
    DiffView: {},
    QueryChart: makeBox(),
    Kanban: makeBox(),
    Gantt: {},
    CodeMirror: makeBox(),
    LexicalMarkdown: makeBox(),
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
  } as unknown as ExtensionUiKit;
}

function makeHost(
  granted: readonly string[] = [
    'documents.read',
    'documents.write',
    'attachments.read',
  ]
): {
  host: Host;
  openCalls: Array<{ id: string; target?: unknown }>;
} {
  const store = new Map<string, { value: unknown; revision: number }>();
  const openCalls: Array<{ id: string; target?: unknown }> = [];
  const messages = enDocReview as Record<string, string>;
  const settingsMap: Record<string, unknown> = {
    'default-export-format': 'markdown',
    'max-import-bytes': 4096,
  };
  const grantedSet = new Set(granted);
  const host: Host = {
    context: {
      packageId: manifest.id,
      version: manifest.version,
      profileId: 'p1',
      installId: 'i1',
      locale: 'en',
      signal: new AbortController().signal,
    },
    ui: {
      openBeside: async () => undefined,
      toast: () => undefined,
      t: (key: string, values?: Record<string, string | number>) => {
        let out = messages[key] ?? key;
        if (values) {
          for (const [k, v] of Object.entries(values)) {
            out = out.replaceAll(`{{${k}}}`, String(v));
          }
        }
        return out;
      },
      async open(id, target) {
        openCalls.push({ id, target });
      },
    },
    data: {} as Host['data'],
    storage: {
      async get<T>(key: string) {
        const entry = store.get(key);
        if (!entry) return undefined;
        return {
          value: structuredClone(entry.value) as T,
          revision: entry.revision,
        };
      },
      async set(key, value, options) {
        const current = store.get(key)?.revision ?? 0;
        if (
          options?.ifRevision !== undefined &&
          options.ifRevision !== current
        ) {
          throw new ExtensionError('invalid_input');
        }
        const revision = current + 1;
        store.set(key, { value: structuredClone(value), revision });
        return { revision };
      },
      async delete(key) {
        store.delete(key);
      },
      async list(options) {
        const prefix = options?.prefix ?? '';
        const limit = options?.limit ?? 100;
        return [...store.keys()]
          .filter((k) => k.startsWith(prefix))
          .slice(0, limit);
      },
    },
    permissions: {
      has: (cap) => grantedSet.has(cap),
      onChange: () => () => undefined,
    },
    settings: {
      get: <T,>(key: string) => settingsMap[key] as T,
      set: async (key, value) => {
        settingsMap[key] = value;
      },
      onChange: () => () => undefined,
    },
    log: {
      info: () => undefined,
      warn: () => undefined,
      error: () => undefined,
    },
  };
  return { host, openCalls };
}

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

describe('rox.doc-review model and validation', () => {
  it('supports anchors across all six formats', () => {
    expect(detectDocumentFormat('guide.md')).toBe('md');
    expect(detectDocumentFormat('report.pdf')).toBe('pdf');
    expect(detectDocumentFormat('spec.docx')).toBe('docx');
    expect(detectDocumentFormat('deck.pptx')).toBe('pptx');
    expect(detectDocumentFormat('budget.xlsx')).toBe('xlsx');
    expect(detectDocumentFormat('page.html')).toBe('html');

    expect(formatAnchorLabel(parseAnchorInput('md', '10-14'))).toBe(
      'Lines 10-14'
    );
    expect(formatAnchorLabel(parseAnchorInput('pdf', 'page 3'))).toBe('Page 3');
    expect(formatAnchorLabel(parseAnchorInput('docx', '2'))).toBe('Page 2');
    expect(formatAnchorLabel(parseAnchorInput('pptx', 'slide 5'))).toBe(
      'Slide 5'
    );
    expect(formatAnchorLabel(parseAnchorInput('xlsx', 'Sales!b4'))).toBe(
      'Sales!B4'
    );
    expect(formatAnchorLabel(parseAnchorInput('html', '#summary'))).toBe(
      'Selector #summary'
    );

    expect(() => parseAnchorInput('pdf', '0')).toThrow(DocReviewError);
    expect(() => parseAnchorInput('xlsx', 'bad-ref')).toThrow(DocReviewError);
    expect(() => parseAnchorInput('md', '9-3')).toThrow(DocReviewError);
  });

  it('handles reply, resolve, reopen, revision guards, filtering, and export', async () => {
    const { host } = makeHost();
    const added = await addComment(host, {
      documentId: 'report.pdf',
      format: 'pdf',
      anchor: { kind: 'page', page: 4 },
      authorId: 'alice',
      body: 'Verify figure <script>alert(1)</script>',
      commentId: 'c1',
    });

    const replied = await replyToComment(host, {
      documentId: 'report.pdf',
      commentId: added.id,
      authorId: 'bob',
      body: 'Checked and updated.',
      ifRevision: 1,
    });
    expect(replied.revision).toBe(2);
    expect(replied.replies).toHaveLength(1);

    await expect(
      setCommentStatus(host, {
        documentId: 'report.pdf',
        commentId: added.id,
        status: 'resolved',
        actorId: 'bob',
        ifRevision: 1,
      })
    ).rejects.toMatchObject({ code: 'revision_conflict' });

    const resolved = await setCommentStatus(host, {
      documentId: 'report.pdf',
      commentId: added.id,
      status: 'resolved',
      actorId: 'bob',
      ifRevision: 2,
    });
    expect(resolved.status).toBe('resolved');
    expect(resolved.resolvedBy).toBe('bob');

    const thread = await loadReviewThread(host, 'report.pdf');
    expect(filterComments(thread.comments, 'open')).toHaveLength(0);
    expect(filterComments(thread.comments, 'resolved')).toHaveLength(1);

    const md = exportReviewSummary(thread, 'markdown', 'all');
    expect(md).toContain('Page 4');
    expect(md).toContain('&lt;script&gt;alert(1)&lt;/script&gt;');
    expect(md).not.toContain('<script>');

    const jsonOut = JSON.parse(exportReviewSummary(thread, 'json', 'all'));
    expect(jsonOut.counts).toEqual({ total: 1, open: 0, resolved: 1 });

    const reopened = await setCommentStatus(host, {
      documentId: 'report.pdf',
      commentId: added.id,
      status: 'open',
      actorId: 'alice',
      ifRevision: 3,
    });
    expect(reopened.status).toBe('open');
  });

  it('validates imported bundles and rejects traversal, malformed, or oversized input', async () => {
    const { host } = makeHost();

    expect(isSafeImportPath('docs/spec.pdf')).toBe(true);
    expect(isSafeImportPath('../secret.pdf')).toBe(false);
    expect(isSafeImportPath('/etc/passwd')).toBe(false);
    expect(isSafeImportPath('file:///tmp/a.pdf')).toBe(false);
    expect(isSafeImportPath('a%2e%2e/b.pdf')).toBe(false);

    await expect(
      validateAndImportBundle(host, 'spec.pdf', 'not-json', 4096)
    ).rejects.toMatchObject({ code: 'bundle_malformed' });

    await expect(
      validateAndImportBundle(
        host,
        'spec.pdf',
        JSON.stringify({ sourcePath: '../escape.pdf', comments: [] }),
        4096
      )
    ).rejects.toMatchObject({ code: 'bundle_unsafe_path' });

    await expect(
      validateAndImportBundle(host, 'spec.pdf', 'x'.repeat(5000), 4096)
    ).rejects.toMatchObject({ code: 'bundle_too_large' });

    const validBundle = JSON.stringify({
      sourcePath: 'reviews/spec.pdf',
      format: 'pdf',
      comments: [
        {
          id: 'imp-1',
          anchor: { kind: 'page', page: 2 },
          authorId: 'reviewer',
          body: 'Clarify scope',
          status: 'open',
        },
      ],
    });
    const first = await validateAndImportBundle(
      host,
      'spec.pdf',
      validBundle,
      4096
    );
    expect(first).toEqual({ imported: 1, total: 1 });
    const second = await validateAndImportBundle(
      host,
      'spec.pdf',
      validBundle,
      4096
    );
    expect(second).toEqual({ imported: 0, total: 1 });
  });
});

describe('rox.doc-review UI views and manifest', () => {
  it('renders DocReviewPanel and DocReviewAction without raw native elements outside stub', async () => {
    const { host, openCalls } = makeHost();
    await addComment(host, {
      documentId: 'deck.pptx',
      format: 'pptx',
      anchor: { kind: 'slide', slide: 2 },
      authorId: 'elena',
      body: 'Tighten chart legend',
      commentId: 's1',
    });

    const target = {
      type: 'document' as const,
      id: 'deck.pptx',
      title: 'Deck',
    };
    render(() => (
      <div>
        <DocReviewAction
          host={host}
          slot="pane-header-action"
          props={{ target }}
        />
        <DocReviewPanel host={host} target={target} />
      </div>
    ));

    await waitFor(() => {
      expect(screen.getByTestId('doc-review-comment-s1')).toBeTruthy();
    });
    expect(screen.getByText('Slide 2')).toBeTruthy();
    expect(screen.getByText('Tighten chart legend')).toBeTruthy();

    fireEvent.click(screen.getByTestId('doc-review-pane-action'));
    expect(openCalls).toEqual([{ id: 'doc-review-panel', target }]);

    fireEvent.click(screen.getByTestId('doc-review-status-btn-s1'));
    await waitFor(() => {
      expect(screen.queryByTestId('doc-review-comment-s1')).toBeNull();
    });
  });

  it('exports valid diagnose and manifest handlers', async () => {
    const { host } = makeHost();
    const problems = await mod.diagnose?.(host);
    expect(problems).toEqual([]);

    const missing = makeHost([]);
    const diag = await mod.diagnose?.(missing.host);
    expect(diag).toHaveLength(3);
    expect(manifest.manifestVersion).toBe('0.2');
    expect(
      (manifest as unknown as ExtensionManifest).contributions.length
    ).toBe(5);
  });
});
