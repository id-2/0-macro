export const BRANCH_GRAPH_KEY = 'branch-graph/snapshot';

export interface CommitDiffFile {
  readonly path: string;
  readonly previousPath?: string;
  readonly kind: 'added' | 'modified' | 'deleted' | 'renamed';
  readonly additions: number;
  readonly deletions: number;
  readonly binary?: boolean;
  readonly patchOmitted?: boolean;
}

export interface CommitRefBadge {
  readonly name: string;
  readonly isRemote: boolean;
  readonly ahead: number;
  readonly behind: number;
}

export interface CommitNodeInput {
  readonly sha: string;
  readonly parents: readonly string[];
  readonly author: string;
  readonly message: string;
  readonly timestamp: string;
  readonly refs: readonly CommitRefBadge[];
  readonly patch?: string;
  readonly files?: readonly CommitDiffFile[];
}

export interface DagNodeLayout {
  readonly commit: CommitNodeInput;
  readonly row: number;
  readonly lane: number;
  readonly isMerge: boolean;
  readonly inCycle: boolean;
}

export interface DagEdgeLayout {
  readonly from: string;
  readonly to: string;
  readonly fromRow: number;
  readonly toRow: number;
  readonly fromLane: number;
  readonly toLane: number;
  readonly isBackEdge: boolean;
}

export interface DagLayoutResult {
  readonly nodes: DagNodeLayout[];
  readonly edges: DagEdgeLayout[];
  readonly laneCount: number;
  readonly hasCycle: boolean;
  readonly cycleCommits: string[];
}

/**
 * Pure deterministic DAG topology layout that handles branches, merges, roots,
 * missing parents, and arbitrary cycles without hanging.
 */
export function layoutCommitDag(
  inputCommits: readonly CommitNodeInput[],
  maxCommits = 200
): DagLayoutResult {
  const limit = Math.max(1, Math.min(200, maxCommits));
  const seenShas = new Set<string>();
  const commits: CommitNodeInput[] = [];
  for (const commit of inputCommits) {
    if (seenShas.has(commit.sha)) continue;
    seenShas.add(commit.sha);
    commits.push(commit);
    if (commits.length >= limit) break;
  }

  const bySha = new Map<string, CommitNodeInput>();
  for (const c of commits) bySha.set(c.sha, c);

  // Kahn's algorithm on edges child -> parent (child precedes parent row).
  const inDegree = new Map<string, number>();
  const childrenMap = new Map<string, string[]>();
  for (const c of commits) {
    inDegree.set(c.sha, 0);
    childrenMap.set(c.sha, []);
  }
  for (const c of commits) {
    const validParents = c.parents.filter((p) => bySha.has(p));
    for (const p of validParents) {
      inDegree.set(p, (inDegree.get(p) ?? 0) + 1);
      childrenMap.get(c.sha)?.push(p);
    }
  }

  // Wait: edges are child -> parent, so inDegree counts children pointing to node.
  const queue: string[] = [];
  for (const c of commits) {
    if ((inDegree.get(c.sha) ?? 0) === 0) {
      queue.push(c.sha);
    }
  }

  const ordered: CommitNodeInput[] = [];
  const placed = new Set<string>();
  while (queue.length > 0) {
    const sha = queue.shift() as string;
    const node = bySha.get(sha);
    if (!node || placed.has(sha)) continue;
    placed.add(sha);
    ordered.push(node);
    for (const parentSha of childrenMap.get(sha) ?? []) {
      const nextDeg = (inDegree.get(parentSha) ?? 0) - 1;
      inDegree.set(parentSha, nextDeg);
      if (nextDeg === 0) queue.push(parentSha);
    }
  }

  // Any remaining nodes are part of or downstream of a cycle; append deterministically.
  const cycleSet = new Set<string>();
  if (ordered.length < commits.length) {
    for (const c of commits) {
      if (!placed.has(c.sha)) {
        cycleSet.add(c.sha);
        placed.add(c.sha);
        ordered.push(c);
      }
    }
  }

  const rowOf = new Map<string, number>();
  ordered.forEach((c, idx) => rowOf.set(c.sha, idx));

  // Deterministic lane assignment preserving first-parent continuity.
  const activeLanes: Array<string | null> = [];
  const laneOf = new Map<string, number>();

  const claimLane = (sha: string): number => {
    const existing = activeLanes.indexOf(sha);
    if (existing >= 0) return existing;
    const free = activeLanes.indexOf(null);
    if (free >= 0) {
      activeLanes[free] = sha;
      return free;
    }
    activeLanes.push(sha);
    return activeLanes.length - 1;
  };

  const nodes: DagNodeLayout[] = ordered.map((commit, row) => {
    const lane = claimLane(commit.sha);
    laneOf.set(commit.sha, lane);

    // Release duplicate slots waiting for this commit.
    for (let i = 0; i < activeLanes.length; i += 1) {
      if (i !== lane && activeLanes[i] === commit.sha) {
        activeLanes[i] = null;
      }
    }

    const forwardParents = commit.parents.filter((p) => {
      const pr = rowOf.get(p);
      return pr !== undefined && pr > row;
    });
    if (forwardParents.length === 0) {
      activeLanes[lane] = null;
    } else {
      activeLanes[lane] = forwardParents[0];
      for (let i = 1; i < forwardParents.length; i += 1) {
        const secondary = forwardParents[i];
        if (!activeLanes.includes(secondary)) {
          const free = activeLanes.indexOf(null);
          if (free >= 0) {
            activeLanes[free] = secondary;
          } else {
            activeLanes.push(secondary);
          }
        }
      }
    }

    return {
      commit,
      row,
      lane,
      isMerge: commit.parents.length > 1,
      inCycle: cycleSet.has(commit.sha),
    };
  });

  const edges: DagEdgeLayout[] = [];
  let hasBackEdge = false;
  for (const node of nodes) {
    for (const parentSha of node.commit.parents) {
      const toRow = rowOf.get(parentSha);
      const toLane = laneOf.get(parentSha);
      if (toRow === undefined || toLane === undefined) continue;
      const isBackEdge = toRow <= node.row;
      if (isBackEdge) hasBackEdge = true;
      edges.push({
        from: node.commit.sha,
        to: parentSha,
        fromRow: node.row,
        toRow,
        fromLane: node.lane,
        toLane,
        isBackEdge,
      });
    }
  }

  const maxLane = nodes.reduce((acc, node) => Math.max(acc, node.lane), 0);
  return {
    nodes,
    edges,
    laneCount: nodes.length === 0 ? 0 : maxLane + 1,
    hasCycle: cycleSet.size > 0 || hasBackEdge,
    cycleCommits: Array.from(cycleSet),
  };
}

export function filterCommits(
  commits: readonly CommitNodeInput[],
  query: string,
  refMode: 'all' | 'local' | 'remote',
  showRemote: boolean
): CommitNodeInput[] {
  const normalized = query.trim().toLowerCase();
  return commits.filter((commit) => {
    const allowedRefs = showRemote
      ? commit.refs
      : commit.refs.filter((r) => !r.isRemote);
    if (refMode === 'local' && !allowedRefs.some((r) => !r.isRemote)) {
      return false;
    }
    if (refMode === 'remote' && !allowedRefs.some((r) => r.isRemote)) {
      return false;
    }
    if (!normalized) return true;
    return (
      commit.sha.toLowerCase().includes(normalized) ||
      commit.message.toLowerCase().includes(normalized) ||
      commit.author.toLowerCase().includes(normalized) ||
      allowedRefs.some((r) => r.name.toLowerCase().includes(normalized))
    );
  });
}
