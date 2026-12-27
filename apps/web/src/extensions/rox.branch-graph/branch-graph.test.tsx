import type {
  Capability,
  ExtensionManifest,
  Host,
} from '@rox-one/extension-sdk';
import { createTestHost } from '@rox-one/extension-sdk/testing';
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
import type { JSX } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import mod from './index';
import {
  BRANCH_GRAPH_KEY,
  type CommitNodeInput,
  filterCommits,
  layoutCommitDag,
} from './model';
import manifest from './rox-extension.json';
import { GraphHeaderAction, GraphPanel } from './views';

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
  const Panel = Object.assign(box, { Header: box, Toolbar: box, Body: box });
  const Card = Object.assign(box, { Header: box, Title: box, Body: box });
  const SplitPanel = Object.assign(box, { Root: box, Header: box, Body: box });
  return {
    Card,
    Panel,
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
    Input: box,
    InputGroup: box,
    TextField: box,
    Select: box,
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
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
    ProgressRing: box,
    ProgressPill: box,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: box,
    FileTree: {},
    ColorPicker: {},
    DatePicker: box,
    CommandMenuShell: box,
    ViewShell: box,
    SplitPanel,
    DiffView: {
      Root: box,
      StyleToggle: () => <button type="button">Style</button>,
      CollapseAll: () => <button type="button">Collapse</button>,
      Stack: () => <div data-testid="diff-stack">diff-content</div>,
    },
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

const SAMPLE_COMMITS: CommitNodeInput[] = [
  {
    sha: 'aaaaaaa1111111',
    parents: ['bbbbbbb2222222', 'ccccccc3333333'],
    author: 'Ada',
    message: 'Merge feature branch',
    timestamp: '2026-12-21T10:00:00Z',
    refs: [{ name: 'main', isRemote: false, ahead: 2, behind: 1 }],
    patch: '--- a/x.ts\n+++ b/x.ts\n@@ -1 +1 @@\n-old\n+new',
    files: [{ path: 'x.ts', kind: 'modified', additions: 1, deletions: 1 }],
  },
  {
    sha: 'bbbbbbb2222222',
    parents: ['ddddddd4444444'],
    author: 'Grace',
    message: 'Base commit update',
    timestamp: '2026-12-21T09:00:00Z',
    refs: [],
  },
  {
    sha: 'ccccccc3333333',
    parents: ['ddddddd4444444'],
    author: 'Ada',
    message: 'Feature commit',
    timestamp: '2026-12-21T08:30:00Z',
    refs: [{ name: 'origin/feat', isRemote: true, ahead: 1, behind: 0 }],
  },
  {
    sha: 'ddddddd4444444',
    parents: [],
    author: 'Ada',
    message: 'Initial commit',
    timestamp: '2026-12-21T08:00:00Z',
    refs: [],
  },
];

const withServerHandlers = {
  ...mod,
  handlers: {
    ...mod.handlers,
    toolInspect: async () => ({ commits: SAMPLE_COMMITS }),
  },
};

beforeEach(() => {
  registerExtensionUiKit(makeTestKit());
});

afterEach(() => {
  cleanup();
  resetExtensionUiKit();
});

function makeFakeHost(
  granted: Capability[],
  initial: Record<string, unknown> = {}
): Host {
  const store = new Map<string, { value: unknown; revision: number }>();
  for (const [key, value] of Object.entries(initial)) {
    store.set(key, { value, revision: 1 });
  }
  const settings = new Map<string, unknown>();
  const controller = new AbortController();
  return {
    context: {
      packageId: manifest.id,
      version: manifest.version,
      profileId: 'p-test',
      installId: 'i-test',
      locale: 'en',
      signal: controller.signal,
    },
    permissions: {
      has: (cap: Parameters<typeof granted.includes>[0]) =>
        granted.includes(cap),
      onChange: () => () => {},
    },
    settings: {
      get: (key: string) => settings.get(key) as never,
      set: async (key: string, val: unknown) => {
        settings.set(key, val);
      },
      onChange: () => () => {},
    },
    storage: {
      get: async (key: string) => store.get(key) as never,
      set: async (key: string, value: unknown) => {
        const rev = (store.get(key)?.revision ?? 0) + 1;
        store.set(key, { value, revision: rev });
        return { revision: rev };
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => [...store.keys()],
    },
    ui: {
      open: vi.fn(async () => {}),
      toast: vi.fn(),
      t: (key: string) => key,
      openBeside: vi.fn(async () => {}),
    },
    log: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
  } as unknown as Host;
}

describe('rox.branch-graph', () => {
  it('computes deterministic DAG lanes and handles cycles safely', () => {
    const diamond = layoutCommitDag(SAMPLE_COMMITS);
    expect(diamond.hasCycle).toBe(false);
    expect(diamond.nodes).toHaveLength(4);
    expect(diamond.laneCount).toBe(2);
    expect(diamond.nodes[0].isMerge).toBe(true);
    expect(filterCommits(SAMPLE_COMMITS, '', 'remote', true)).toHaveLength(1);

    const cyclic = layoutCommitDag([
      {
        sha: 'c1',
        parents: ['c2'],
        author: 'a',
        message: 'one',
        timestamp: '2026-12-21T01:00:00Z',
        refs: [],
      },
      {
        sha: 'c2',
        parents: ['c1'],
        author: 'a',
        message: 'two',
        timestamp: '2026-12-21T02:00:00Z',
        refs: [],
      },
    ]);
    expect(cyclic.hasCycle).toBe(true);
    expect(cyclic.nodes).toHaveLength(2);
    expect(cyclic.edges.some((e) => e.isBackEdge)).toBe(true);
  });

  it('renders semantic SVG DAG, ahead/behind badges, DiffView preview, and header slot', async () => {
    const testHost = createTestHost({
      manifest: manifest as unknown as ExtensionManifest,
      module: withServerHandlers,
      granted: ['projects.read', 'files.read'],
    });
    await testHost.activate();
    expect(testHost.registrations().panel).toBe(1);
    expect(testHost.registrations().slot).toBe(1);
    expect(testHost.registrations().agentTool).toBe(1);

    const host = makeFakeHost(['projects.read', 'files.read'], {
      [BRANCH_GRAPH_KEY]: SAMPLE_COMMITS,
    });
    render(() => (
      <div>
        <GraphHeaderAction host={host} />
        <GraphPanel host={host} />
      </div>
    ));

    await waitFor(() => {
      expect(screen.getByTestId('branch-graph-svg')).toBeTruthy();
    });
    expect(screen.getByTestId('diff-stack')).toBeTruthy();
    fireEvent.click(screen.getByTestId('branch-graph-header-action'));
    await testHost.deactivate();
    expect(testHost.registrations().agentTool).toBe(0);
  });
});
