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
import enOpenspecReview from '../../lib/i18n/locales/en/extOpenspecReview';
import mod from './index';
import {
  buildSpecPatch,
  exportOpenspecMarkdown,
  filterOpenspecComments,
  nextStatusForAction,
  type OpenspecComment,
  OpenspecError,
  saveOpenspecThread,
  transitionOpenspecComment,
} from './model';
import manifest from './rox-extension.json';
import { OpenspecPanel } from './views';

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
  const DiffCtx = createContext<{ patch: () => string; style: () => string }>({
    patch: () => '',
    style: () => 'unified',
  });

  const makeBox =
    () =>
    (props: {
      children?: JSX.Element;
      class?: string;
      'data-testid'?: string;
      'data-severity'?: string;
      'data-status'?: string;
      'data-ext-panel'?: string;
    }) => (
      <div
        class={props.class}
        data-testid={props['data-testid']}
        data-severity={props['data-severity']}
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
      TextArea: (props: { 'data-testid'?: string; rows?: number }) => {
        const ctx = useContext(TextFieldCtx);
        return (
          <textarea
            rows={props.rows}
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
    Badge: (props: { children?: JSX.Element; class?: string }) => (
      <span class={props.class}>{props.children}</span>
    ),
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
    DiffView: {
      Root: (props: {
        patch: string;
        diffStyle: string;
        children?: JSX.Element;
      }) => (
        <DiffCtx.Provider
          value={{ patch: () => props.patch, style: () => props.diffStyle }}
        >
          <div data-testid="diff-root" data-style={props.diffStyle}>
            {props.children}
          </div>
        </DiffCtx.Provider>
      ),
      Stack: () => {
        const ctx = useContext(DiffCtx);
        return <pre data-testid="diff-patch">{ctx.patch()}</pre>;
      },
      StyleToggle: (props: {
        value: string;
        onChange: (style: 'unified' | 'split') => void;
      }) => (
        <button
          type="button"
          data-testid="diff-style-toggle"
          onClick={() =>
            props.onChange(props.value === 'unified' ? 'split' : 'unified')
          }
        >
          {props.value}
        </button>
      ),
    },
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

function sampleComments(): OpenspecComment[] {
  return [
    {
      id: 'os-1',
      specId: 'api-v2.spec',
      section: 'Auth',
      authorId: 'alice',
      severity: 'blocker',
      status: 'open',
      summary: 'Require HTTPS callback',
      body: 'Reject plain HTTP redirect URIs.',
      beforeSnippet: 'allowHttp: true',
      afterSnippet: 'allowHttp: false',
      revision: 1,
      createdAt: '2026-12-21T00:00:00Z',
      updatedAt: '2026-12-21T00:00:00Z',
    },
    {
      id: 'os-2',
      specId: 'api-v2.spec',
      section: 'Limits',
      authorId: 'bob',
      severity: 'nit',
      status: 'open',
      summary: 'Clarify unit <script>x</script>',
      body: 'State milliseconds explicitly.',
      beforeSnippet: 'timeout: 10',
      afterSnippet: 'timeoutMs: 10000',
      revision: 1,
      createdAt: '2026-12-21T00:00:00Z',
      updatedAt: '2026-12-21T00:00:00Z',
    },
  ];
}

function makeHost(
  granted: readonly string[] = [
    'documents.read',
    'documents.write',
    'projects.read',
  ]
): {
  host: Host;
  openCalls: Array<{ id: string; target?: unknown }>;
} {
  const store = new Map<string, { value: unknown; revision: number }>();
  const openCalls: Array<{ id: string; target?: unknown }> = [];
  const messages = enOpenspecReview as Record<string, string>;
  const settingsMap: Record<string, unknown> = {
    'require-revision-match': true,
    'default-severity-filter': 'all',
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

describe('rox.openspec-review model and state machine', () => {
  it('enforces valid state transitions and optimistic ifRevision guards', async () => {
    expect(nextStatusForAction('open', 'apply')).toBe('applied');
    expect(nextStatusForAction('open', 'dismiss')).toBe('dismissed');
    expect(nextStatusForAction('applied', 'resolve')).toBe('resolved');
    expect(nextStatusForAction('resolved', 'reopen')).toBe('open');
    expect(() => nextStatusForAction('open', 'reopen')).toThrow(OpenspecError);
    expect(() => nextStatusForAction('resolved', 'apply')).toThrow(
      OpenspecError
    );

    const { host } = makeHost();
    await saveOpenspecThread(host, {
      specId: 'api-v2.spec',
      revision: 0,
      comments: sampleComments(),
    });

    await expect(
      transitionOpenspecComment(host, {
        specId: 'api-v2.spec',
        commentId: 'os-1',
        action: 'apply',
        ifRevision: 99,
        actorId: 'alice',
      })
    ).rejects.toMatchObject({ code: 'revision_conflict' });

    const applied = await transitionOpenspecComment(host, {
      specId: 'api-v2.spec',
      commentId: 'os-1',
      action: 'apply',
      ifRevision: 1,
      actorId: 'alice',
      note: 'Updated auth section.',
    });
    expect(applied.status).toBe('applied');
    expect(applied.revision).toBe(2);
    expect(applied.resolutionNote).toBe('Updated auth section.');
  });

  it('builds unified patches, filters by severity, and escapes markdown export', () => {
    const comments = sampleComments();
    const diff = buildSpecPatch(comments[0]);
    expect(diff.file.additions).toBe(1);
    expect(diff.file.deletions).toBe(1);
    expect(diff.patch).toContain('-allowHttp: true');
    expect(diff.patch).toContain('+allowHttp: false');

    expect(filterOpenspecComments(comments, 'open', 'blocker')).toHaveLength(1);
    expect(filterOpenspecComments(comments, 'open', 'major')).toHaveLength(0);

    const md = exportOpenspecMarkdown('api-v2.spec', comments, 'all');
    expect(md).toContain('blocker=1, major=0, minor=0, nit=1');
    expect(md).toContain('&lt;script&gt;x&lt;/script&gt;');
    expect(md).not.toContain('<script>');
  });
});

describe('rox.openspec-review UI views and manifest', () => {
  it('renders DiffView patches, severity badges, and transitions comments', async () => {
    const { host } = makeHost();
    await saveOpenspecThread(host, {
      specId: 'api-v2.spec',
      revision: 0,
      comments: sampleComments(),
    });

    const target = {
      type: 'document' as const,
      id: 'api-v2.spec',
      title: 'API v2 Spec',
    };
    render(() => <OpenspecPanel host={host} target={target} />);

    await waitFor(() => {
      expect(screen.getByTestId('openspec-card-os-1')).toBeTruthy();
    });
    expect(
      screen.getByTestId('openspec-card-os-1').getAttribute('data-severity')
    ).toBe('blocker');
    expect(screen.getAllByTestId('diff-patch')[0].textContent).toContain(
      '+allowHttp: false'
    );

    fireEvent.click(screen.getByTestId('diff-style-toggle'));
    expect(
      screen.getAllByTestId('diff-root')[0].getAttribute('data-style')
    ).toBe('split');

    fireEvent.click(screen.getByTestId('openspec-action-apply-os-1'));
    await waitFor(() => {
      expect(screen.queryByTestId('openspec-card-os-1')).toBeNull();
    });
  });

  it('wires reviewSpec objectAction, diagnose, and v0.2 manifest', async () => {
    const { host, openCalls } = makeHost();
    const target = {
      type: 'document' as const,
      id: 'api-v2.spec',
      title: 'API v2 Spec',
    };
    await (
      mod.handlers.reviewSpec as (
        h: Host,
        objs: (typeof target)[]
      ) => Promise<void>
    )(host, [target]);
    expect(openCalls).toEqual([{ id: 'openspec-panel', target }]);

    expect(await mod.diagnose?.(host)).toEqual([]);
    const missing = makeHost([]);
    expect(await mod.diagnose?.(missing.host)).toHaveLength(3);
    expect(manifest.manifestVersion).toBe('0.2');
    expect(
      (manifest as unknown as ExtensionManifest).contributions.length
    ).toBe(4);
  });
});
