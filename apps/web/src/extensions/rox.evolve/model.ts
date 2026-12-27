// Data model and helpers for `rox.evolve`.

import type { Host } from '@rox-one/extension-sdk';

export type KnowledgeKind = 'wiki' | 'rule';

export type CandidateStatus = 'pending' | 'approved' | 'rejected' | 'deferred';

export interface KnowledgeEntry {
  readonly id: string;
  readonly kind: KnowledgeKind;
  readonly title: string;
  readonly summary: string;
  readonly provenance: string;
}

export interface EvolveCandidate extends KnowledgeEntry {
  readonly status: CandidateStatus;
}

export interface EvolveState {
  readonly entries: readonly KnowledgeEntry[];
  readonly candidates: readonly EvolveCandidate[];
}

export const EVOLVE_STORAGE_KEY = 'evolve/state';

export const DEFAULT_EVOLVE_STATE: EvolveState = {
  entries: [
    {
      id: 'wiki-1',
      kind: 'wiki',
      title: 'Extension UI kit rules',
      summary:
        'Extension views use semantic tokens and @rox-one/extension-sdk/ui primitives.',
      provenance: 'docs:extension-sdk',
    },
    {
      id: 'rule-1',
      kind: 'rule',
      title: 'Keep canonical checkouts read-only',
      summary: 'Perform all feature edits inside linked worktrees.',
      provenance: 'policy:worktrees',
    },
  ],
  candidates: [
    {
      id: 'cand-1',
      kind: 'rule',
      title: 'Verify manifest handler parity',
      summary:
        'Confirm every Rust HANDLERS slice matches rox-extension.json handlers.',
      provenance: 'session:w2-6',
      status: 'pending',
    },
    {
      id: 'cand-2',
      kind: 'wiki',
      title: 'Snapshot diff formatting',
      summary: 'Use unified patch headers for DiffView previews.',
      provenance: 'pr:418',
      status: 'pending',
    },
  ],
};

export function applyCandidateDecision(
  state: EvolveState,
  candidateId: string,
  decision: Exclude<CandidateStatus, 'pending'>
): EvolveState {
  const target = state.candidates.find((item) => item.id === candidateId);
  if (!target) return state;
  const candidates = state.candidates.map((item) =>
    item.id === candidateId ? { ...item, status: decision } : item
  );
  const alreadyPresent = state.entries.some((entry) => entry.id === target.id);
  const entries =
    decision === 'approved' && !alreadyPresent
      ? [
          {
            id: target.id,
            kind: target.kind,
            title: target.title,
            summary: target.summary,
            provenance: target.provenance,
          },
          ...state.entries,
        ]
      : state.entries;
  return { entries, candidates };
}

export async function loadEvolveState(host: Host): Promise<EvolveState> {
  const stored = await host.storage.get<EvolveState>(EVOLVE_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value.entries)
    ? stored.value
    : DEFAULT_EVOLVE_STATE;
}

export async function saveEvolveState(
  host: Host,
  state: EvolveState
): Promise<void> {
  await host.storage.set(EVOLVE_STORAGE_KEY, state);
}
