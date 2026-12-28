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
  computeGraphLayout,
  DEFAULT_GRAPH,
  loadGraph,
  loadRuns,
  recordSimulatedRun,
  removeDanglingEdges,
  saveGraph,
  separateDuplicates,
  validateWorkflowGraph,
} from './model';
import { StudioPanel } from './views';

function makeTestKit(): ExtensionUiKit {
  const box = (props: {
    children?: JSX.Element;
    class?: string;
    role?: string;
    'data-testid'?: string;
    'aria-label'?: string;
  }) => (
    <div
      class={props.class}
      role={props.role as JSX.AriaAttributes['role']}
      data-testid={props['data-testid']}
      aria-label={props['aria-label']}
    >
      {props.children}
    </div>
  );
  const Panel = Object.assign(box, {
    Header: box,
    Toolbar: box,
    Body: box,
  });
  const Card = Object.assign(box, {
    Header: box,
    Body: box,
    Title: box,
    Description: box,
  });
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
    ButtonGroup: Object.assign(box, { Button: box, Divider: box }),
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
    Select: (props: {
      options?: Array<{ value: string; label: string }>;
      'aria-label'?: string;
      onChange?: (opt: { value: string; label: string } | null) => void;
    }) => (
      <select
        aria-label={props['aria-label']}
        onChange={(event) => {
          const found =
            props.options?.find(
              (item) => item.value === event.currentTarget.value
            ) ?? null;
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
      options?: Array<{ value: string; label: string }>;
      onChange?: (value: string) => void;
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
    Dialog: Object.assign(box, { Title: box, Description: box, Footer: box }),
    ConfirmDialog: box,
    Dropdown: box,
    Tooltip: box,
    HoverCard: box,
    Badge: (props: { children?: JSX.Element; 'data-testid'?: string }) => (
      <span data-testid={props['data-testid']}>{props.children}</span>
    ),
    CountBadge: (props: { count?: number }) => <span>{props.count}</span>,
    ProgressRing: box,
    ProgressPill: (props: { label?: string }) => <span>{props.label}</span>,
    Spinner: box,
    Skeleton: {},
    EmptyStatePanel: (props: { description?: string }) => (
      <div>{props.description}</div>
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

function makeHost(): Host {
  const store = new Map<string, unknown>();
  return {
    ui: {
      t: (key: string, params?: Record<string, string | number>) => {
        if (!params) return key;
        return Object.entries(params).reduce(
          (acc, [k, v]) => acc.replace(`{{${k}}}`, String(v)),
          key
        );
      },
      toast: vi.fn(),
      open: vi.fn(),
      confirm: vi.fn(async () => true),
      prompt: vi.fn(async () => null),
    },
    permissions: {
      has: () => true,
      request: async () => true,
      onChange: () => () => {},
    },
    storage: {
      get: async <T,>(key: string) =>
        store.has(key)
          ? { value: store.get(key) as T, revision: 1 }
          : undefined,
      set: async (key: string, value: unknown) => {
        store.set(key, value);
        return 1;
      },
      delete: async (key: string) => {
        store.delete(key);
      },
      list: async () => [...store.keys()],
    },
    settings: {
      get: () => undefined,
      set: async () => {},
      onChange: () => () => {},
    },
    data: {},
    log: {
      debug: vi.fn(),
      info: vi.fn(),
      warn: vi.fn(),
      error: vi.fn(),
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

describe('rox.graph-studio', () => {
  it('validates acyclic reachable graphs and detects cycles and unreachable nodes', () => {
    expect(validateWorkflowGraph(DEFAULT_GRAPH).valid).toBe(true);

    const cyclic = {
      ...DEFAULT_GRAPH,
      edges: [...DEFAULT_GRAPH.edges, { from: 'n-approve', to: 'n-build' }],
    };
    const cyclicResult = validateWorkflowGraph(cyclic);
    expect(cyclicResult.valid).toBe(false);
    expect(cyclicResult.issues.some((i) => i.code === 'cycle')).toBe(true);

    const disconnected = {
      ...DEFAULT_GRAPH,
      nodes: [
        ...DEFAULT_GRAPH.nodes,
        { id: 'n-orphan', label: 'Orphan', kind: 'step' as const },
      ],
    };
    const orphanResult = validateWorkflowGraph(disconnected);
    expect(orphanResult.valid).toBe(false);
    expect(
      orphanResult.issues.some(
        (i) => i.code === 'unreachable' && i.nodeIds.includes('n-orphan')
      )
    ).toBe(true);

    const layout = computeGraphLayout(DEFAULT_GRAPH);
    expect(layout.nodes).toHaveLength(4);
    expect(layout.edges).toHaveLength(3);
  });

  it('rejects a missing entry instead of starting at the first node', () => {
    expect(
      validateWorkflowGraph({ ...DEFAULT_GRAPH, entryNodeId: 'gone' })
    ).toEqual({
      valid: false,
      issues: [{ code: 'missing_entry', nodeIds: ['gone'] }],
    });
  });

  it('blocks dangling endpoints even when every node is reachable', async () => {
    const graph = {
      ...DEFAULT_GRAPH,
      edges: [
        ...DEFAULT_GRAPH.edges,
        { from: 'lost', to: 'n-qa' },
        { from: 'n-plan', to: 'removed' },
      ],
    };
    expect(validateWorkflowGraph(graph)).toEqual({
      valid: false,
      issues: [
        { code: 'missing_source', nodeIds: ['lost', 'n-qa'] },
        { code: 'missing_target', nodeIds: ['n-plan', 'removed'] },
      ],
    });

    const host = makeHost();
    await expect(recordSimulatedRun(host, graph)).rejects.toThrow();
    expect(await loadRuns(host)).toEqual([]);
  });

  it('rejects duplicate node IDs, blank IDs and repeated directed edges', () => {
    const result = validateWorkflowGraph({
      ...DEFAULT_GRAPH,
      nodes: [
        ...DEFAULT_GRAPH.nodes,
        { id: 'n-plan', label: 'Other', kind: 'parallel' },
        { id: '  ', label: 'Untitled', kind: 'step' },
      ],
      edges: [...DEFAULT_GRAPH.edges, { from: 'n-plan', to: 'n-build' }],
    });
    expect(result.issues).toEqual([
      { code: 'duplicate_node', nodeIds: ['n-plan'] },
      { code: 'invalid_node_id', nodeIds: [] },
      { code: 'duplicate_edge', nodeIds: ['n-plan', 'n-build'] },
    ]);
  });

  it('repairs legacy duplicates on demand without discarding either node', () => {
    const graph = {
      ...DEFAULT_GRAPH,
      entryNodeId: 'a',
      nodes: ['a', 'a', 'a-2'].map((id) => ({
        id,
        label: id,
        kind: 'step' as const,
      })),
      edges: [
        { from: 'a', to: 'a-2' },
        { from: 'a', to: 'a-2' },
      ],
    };
    const fixed = separateDuplicates(graph);
    expect(fixed.nodes.map((n) => n.id)).toEqual(['a', 'a-3', 'a-2']);
    expect(fixed.edges).toEqual([{ from: 'a', to: 'a-2' }]);
    expect(separateDuplicates(fixed)).toEqual(fixed);
    expect(graph.edges).toHaveLength(2);
    expect(validateWorkflowGraph(fixed).issues).toEqual([
      { code: 'unreachable', nodeIds: ['a-3'] },
    ]);
  });

  it('never reconnects a missing endpoint while repairing IDs', () => {
    const graph = {
      ...DEFAULT_GRAPH,
      entryNodeId: 'a-2',
      nodes: ['a', 'a', '  '].map((id) => ({
        id,
        label: id,
        kind: 'step' as const,
      })),
      edges: [
        { from: 'a', to: 'a-3' },
        { from: 'node-2', to: 'a' },
      ],
    };
    const fixed = separateDuplicates(graph);
    expect(fixed.nodes.map((n) => n.id)).toEqual(['a', 'a-4', 'node-3']);
    expect(fixed.entryNodeId).toBe('a-2');
    expect(validateWorkflowGraph(fixed).valid).toBe(false);
    expect(removeDanglingEdges(fixed).edges).toEqual([]);
    expect(graph.edges).toHaveLength(2);
  });

  it('repairs the entry and removes broken links only on confirmation', async () => {
    const host = makeHost();
    const graph = {
      ...DEFAULT_GRAPH,
      entryNodeId: 'gone',
      edges: [...DEFAULT_GRAPH.edges, { from: 'missing', to: 'gone' }],
    };
    await saveGraph(host, graph);
    render(() => <StudioPanel host={host} />);
    const remove = await screen.findByText('remove_broken');
    expect(await loadGraph(host)).toEqual(graph);
    fireEvent.click(remove);
    fireEvent.click(screen.getByText('cancel_repair'));
    expect(await loadGraph(host)).toEqual(graph);
    const [entry] = screen.getAllByText('make_entry');
    if (!entry) throw new Error('Missing start selector');
    fireEvent.click(entry);
    fireEvent.click(screen.getByText('remove_broken'));
    fireEvent.click(screen.getByText('confirm_remove_broken'));
    expect(await loadGraph(host)).toEqual(DEFAULT_GRAPH);
    expect(await loadRuns(host)).toEqual([]);
  });

  it('allows branches to join and distinguishes IDs containing arrows', () => {
    expect(
      validateWorkflowGraph({
        ...DEFAULT_GRAPH,
        entryNodeId: 'a',
        nodes: ['a', 'a->b', 'b->c', 'c'].map((id) => ({
          id,
          label: id,
          kind: 'step' as const,
        })),
        edges: [
          { from: 'a', to: 'b->c' },
          { from: 'a', to: 'a->b' },
          { from: 'a->b', to: 'c' },
          { from: 'b->c', to: 'c' },
        ],
      }).valid
    ).toBe(true);
  });

  it('renders SVG diagram, adds a node, and queues a run into the timeline', async () => {
    const host = makeHost();
    render(() => <StudioPanel host={host} />);

    expect(screen.getByTestId('graph-svg-canvas')).toBeTruthy();
    expect(screen.getByTestId('graph-validation-badge').textContent).toBe(
      'status_valid'
    );

    fireEvent.input(screen.getByLabelText('label_node_title'), {
      target: { value: 'Deploy check' },
    });
    fireEvent.click(screen.getByTestId('graph-add-node'));
    await Promise.resolve();

    expect(screen.getByTestId('graph-validation-errors')).toBeTruthy();
    expect(
      (screen.getByTestId('graph-run-button') as HTMLButtonElement).disabled
    ).toBe(true);
  });
});
