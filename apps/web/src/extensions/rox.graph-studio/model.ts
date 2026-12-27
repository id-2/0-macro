// Data model, SVG layout, and validation for `rox.graph-studio`.

import type { Host } from '@rox-one/extension-sdk';

export type WorkflowNodeKind = 'step' | 'loop' | 'approval' | 'parallel';

export type WorkflowRunStatus =
  | 'pending'
  | 'running'
  | 'waiting'
  | 'done'
  | 'failed';

export interface WorkflowNode {
  readonly id: string;
  readonly label: string;
  readonly kind: WorkflowNodeKind;
}

export interface WorkflowEdge {
  readonly from: string;
  readonly to: string;
}

export interface WorkflowGraph {
  readonly id: string;
  readonly name: string;
  readonly entryNodeId: string;
  readonly nodes: readonly WorkflowNode[];
  readonly edges: readonly WorkflowEdge[];
}

export interface ValidationIssue {
  readonly code: 'empty' | 'cycle' | 'unreachable';
  readonly nodeIds: readonly string[];
}

export interface ValidationResult {
  readonly valid: boolean;
  readonly issues: readonly ValidationIssue[];
}

export interface LayoutNode {
  readonly node: WorkflowNode;
  readonly x: number;
  readonly y: number;
  readonly depth: number;
}

export interface LayoutEdge {
  readonly key: string;
  readonly fromX: number;
  readonly fromY: number;
  readonly toX: number;
  readonly toY: number;
}

export interface GraphLayout {
  readonly width: number;
  readonly height: number;
  readonly nodes: readonly LayoutNode[];
  readonly edges: readonly LayoutEdge[];
}

export interface TimelineEntry {
  readonly nodeId: string;
  readonly label: string;
  readonly kind: WorkflowNodeKind;
  readonly status: WorkflowRunStatus;
  readonly startedAt: string;
  readonly durationMs: number;
}

export interface WorkflowRunRecord {
  readonly runId: string;
  readonly graphId: string;
  readonly graphName: string;
  readonly status: WorkflowRunStatus;
  readonly startedAt: string;
  readonly timeline: readonly TimelineEntry[];
}

export const GRAPH_STORAGE_KEY = 'graph-studio/graph';
export const RUNS_STORAGE_KEY = 'graph-studio/runs';
export const NODE_KINDS: readonly WorkflowNodeKind[] = [
  'step',
  'loop',
  'approval',
  'parallel',
];

export const DEFAULT_GRAPH: WorkflowGraph = {
  id: 'default-flow',
  name: 'Release review flow',
  entryNodeId: 'n-plan',
  nodes: [
    { id: 'n-plan', label: 'Plan changes', kind: 'step' },
    { id: 'n-build', label: 'Build loop', kind: 'loop' },
    { id: 'n-qa', label: 'Parallel checks', kind: 'parallel' },
    { id: 'n-approve', label: 'Owner approval', kind: 'approval' },
  ],
  edges: [
    { from: 'n-plan', to: 'n-build' },
    { from: 'n-build', to: 'n-qa' },
    { from: 'n-qa', to: 'n-approve' },
  ],
};

export function validateWorkflowGraph(graph: WorkflowGraph): ValidationResult {
  if (graph.nodes.length === 0) {
    return {
      valid: false,
      issues: [{ code: 'empty', nodeIds: [] }],
    };
  }
  const nodeIds = new Set(graph.nodes.map((node) => node.id));
  const adjacency = new Map<string, string[]>();
  for (const node of graph.nodes) {
    adjacency.set(node.id, []);
  }
  for (const edge of graph.edges) {
    if (nodeIds.has(edge.from) && nodeIds.has(edge.to)) {
      adjacency.get(edge.from)?.push(edge.to);
    }
  }

  const issues: ValidationIssue[] = [];
  const entry = nodeIds.has(graph.entryNodeId)
    ? graph.entryNodeId
    : (graph.nodes[0]?.id ?? '');

  // Reachability BFS from entry node.
  const reachable = new Set<string>();
  const queue: string[] = entry ? [entry] : [];
  while (queue.length > 0) {
    const current = queue.shift();
    if (!current || reachable.has(current)) continue;
    reachable.add(current);
    for (const next of adjacency.get(current) ?? []) {
      if (!reachable.has(next)) queue.push(next);
    }
  }
  const unreachable = graph.nodes
    .map((node) => node.id)
    .filter((id) => !reachable.has(id));
  if (unreachable.length > 0) {
    issues.push({ code: 'unreachable', nodeIds: unreachable });
  }

  // Cycle detection via 3-color DFS.
  const state = new Map<string, 0 | 1 | 2>();
  const cycleSet = new Set<string>();
  const stack: string[] = [];

  const visit = (id: string) => {
    state.set(id, 1);
    stack.push(id);
    for (const next of adjacency.get(id) ?? []) {
      const nextState = state.get(next) ?? 0;
      if (nextState === 1) {
        const startIdx = stack.indexOf(next);
        for (let i = Math.max(0, startIdx); i < stack.length; i += 1) {
          const member = stack[i];
          if (member) cycleSet.add(member);
        }
      } else if (nextState === 0) {
        visit(next);
      }
    }
    stack.pop();
    state.set(id, 2);
  };

  for (const node of graph.nodes) {
    if ((state.get(node.id) ?? 0) === 0) visit(node.id);
  }
  if (cycleSet.size > 0) {
    issues.push({ code: 'cycle', nodeIds: [...cycleSet] });
  }

  return {
    valid: issues.length === 0,
    issues,
  };
}

export function computeGraphLayout(graph: WorkflowGraph): GraphLayout {
  const nodeWidth = 148;
  const nodeHeight = 52;
  const colGap = 52;
  const rowGap = 28;
  const padX = 24;
  const padY = 24;

  const depths = new Map<string, number>();
  const nodeIds = new Set(graph.nodes.map((node) => node.id));
  const adjacency = new Map<string, string[]>();
  for (const node of graph.nodes) adjacency.set(node.id, []);
  for (const edge of graph.edges) {
    if (nodeIds.has(edge.from) && nodeIds.has(edge.to)) {
      adjacency.get(edge.from)?.push(edge.to);
    }
  }

  const entry = nodeIds.has(graph.entryNodeId)
    ? graph.entryNodeId
    : (graph.nodes[0]?.id ?? '');
  if (entry) {
    const queue: Array<{ id: string; depth: number }> = [
      { id: entry, depth: 0 },
    ];
    while (queue.length > 0) {
      const current = queue.shift();
      if (!current) continue;
      const existing = depths.get(current.id);
      if (existing !== undefined && existing <= current.depth) continue;
      if (current.depth > graph.nodes.length) continue;
      depths.set(current.id, current.depth);
      for (const next of adjacency.get(current.id) ?? []) {
        queue.push({ id: next, depth: current.depth + 1 });
      }
    }
  }

  let maxDepth = 0;
  for (const d of depths.values()) {
    if (d > maxDepth) maxDepth = d;
  }
  const byDepth = new Map<number, WorkflowNode[]>();
  for (const node of graph.nodes) {
    const depth = depths.get(node.id) ?? maxDepth + 1;
    const bucket = byDepth.get(depth) ?? [];
    bucket.push(node);
    byDepth.set(depth, bucket);
  }

  const laidOutNodes: LayoutNode[] = [];
  const positionById = new Map<string, { x: number; y: number }>();
  let totalCols = 0;
  let maxRows = 1;
  const sortedDepths = [...byDepth.keys()].sort((a, b) => a - b);
  for (const [colIdx, depth] of sortedDepths.entries()) {
    const bucket = byDepth.get(depth) ?? [];
    totalCols = Math.max(totalCols, colIdx + 1);
    maxRows = Math.max(maxRows, bucket.length);
    for (const [rowIdx, node] of bucket.entries()) {
      const x = padX + colIdx * (nodeWidth + colGap);
      const y = padY + rowIdx * (nodeHeight + rowGap);
      laidOutNodes.push({ node, x, y, depth });
      positionById.set(node.id, { x, y });
    }
  }

  const edges: LayoutEdge[] = [];
  for (const edge of graph.edges) {
    const fromPos = positionById.get(edge.from);
    const toPos = positionById.get(edge.to);
    if (!fromPos || !toPos) continue;
    edges.push({
      key: `${edge.from}->${edge.to}`,
      fromX: fromPos.x + nodeWidth,
      fromY: fromPos.y + nodeHeight / 2,
      toX: toPos.x,
      toY: toPos.y + nodeHeight / 2,
    });
  }

  return {
    width: Math.max(
      240,
      padX * 2 + totalCols * nodeWidth + Math.max(0, totalCols - 1) * colGap
    ),
    height: Math.max(
      120,
      padY * 2 + maxRows * nodeHeight + Math.max(0, maxRows - 1) * rowGap
    ),
    nodes: laidOutNodes,
    edges,
  };
}

export async function loadGraph(host: Host): Promise<WorkflowGraph> {
  const stored = await host.storage.get<WorkflowGraph>(GRAPH_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value.nodes)
    ? stored.value
    : DEFAULT_GRAPH;
}

export async function saveGraph(
  host: Host,
  graph: WorkflowGraph
): Promise<void> {
  await host.storage.set(GRAPH_STORAGE_KEY, graph);
}

export async function loadRuns(host: Host): Promise<WorkflowRunRecord[]> {
  const stored = await host.storage.get<WorkflowRunRecord[]>(RUNS_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value) ? stored.value : [];
}

export async function recordSimulatedRun(
  host: Host,
  graph: WorkflowGraph
): Promise<WorkflowRunRecord> {
  const nowIso = new Date().toISOString();
  const runId = `run-${Date.now()}`;
  const timeline: TimelineEntry[] = graph.nodes.map((node, idx) => ({
    nodeId: node.id,
    label: node.label,
    kind: node.kind,
    status:
      node.kind === 'approval' ? 'waiting' : idx === 0 ? 'done' : 'running',
    startedAt: nowIso,
    durationMs: (idx + 1) * 180,
  }));
  const record: WorkflowRunRecord = {
    runId,
    graphId: graph.id,
    graphName: graph.name,
    status: timeline.some((item) => item.status === 'waiting')
      ? 'waiting'
      : 'running',
    startedAt: nowIso,
    timeline,
  };
  const existing = await loadRuns(host);
  await host.storage.set(RUNS_STORAGE_KEY, [record, ...existing].slice(0, 20));
  return record;
}
