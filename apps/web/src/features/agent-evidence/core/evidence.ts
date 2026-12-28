/** The nine groups a result's evidence answers for, in reading order. */
const EVIDENCE_GROUPS = [
  'source',
  'instructions',
  'executor',
  'access',
  'actions',
  'changes',
  'checks',
  'review',
  'integrity',
] as const;

export type EvidenceGroup = (typeof EVIDENCE_GROUPS)[number];

export type EvidenceMissingReason = 'not_recorded' | 'not_supported';

export type EvidenceVerdict =
  | 'tampered'
  | 'no_result'
  | 'outdated'
  | 'changes_requested'
  | 'approved'
  | 'review_required'
  | 'checks_failed'
  | 'checks_pending'
  | 'unverified'
  | 'checks_passed';

export type EvidenceDecision = 'approved' | 'changes_requested';

export type EvidenceCheck = { name: string; conclusion?: string | null };

/** What is recorded about an agent session's latest result. */
export type Evidence = {
  setup?: {
    model: string;
    harness: string;
    compute: string;
    taskId?: string | null;
    instructionsSha256?: string | null;
  } | null;
  changes?: {
    changesetId: string;
    repository?: string | null;
    baseSha?: string | null;
    headSha?: string | null;
    additions: number;
    deletions: number;
    filesTotal: number;
    rules: 'unchanged' | 'changed' | 'unknown';
    changedRulePaths: string[];
  } | null;
  actions?: { counts: { count: number }[]; truncated: boolean } | null;
  checks?: { runs: EvidenceCheck[] } | null;
  review?: { reviewer: string; decision: EvidenceDecision } | null;
  integrity?: { intact: boolean } | null;
  missing: { group: EvidenceGroup; reason: EvidenceMissingReason }[];
  verdict: EvidenceVerdict;
};

/** Why `group` has nothing to show, or `undefined` when it has something. */
export function missingReason(
  evidence: Pick<Evidence, 'missing'>,
  group: EvidenceGroup
): EvidenceMissingReason | undefined {
  return evidence.missing.find((missing) => missing.group === group)?.reason;
}

/** A session that never produced a result has nothing to vouch for. */
export function hasSomethingToShow(evidence: Pick<Evidence, 'verdict'>) {
  return evidence.verdict !== 'no_result';
}

/**
 * A record that was altered cannot carry a decision, and neither can a result
 * that may already have been replaced. The server refuses both.
 */
export function takesReview(evidence: Pick<Evidence, 'verdict'>) {
  return evidence.verdict !== 'tampered' && evidence.verdict !== 'outdated';
}

export type VerdictTone = 'success' | 'alert' | 'failure' | 'neutral';

const VERDICT_TONES: Record<EvidenceVerdict, VerdictTone> = {
  tampered: 'failure',
  no_result: 'neutral',
  outdated: 'alert',
  changes_requested: 'alert',
  approved: 'success',
  review_required: 'alert',
  checks_failed: 'failure',
  checks_pending: 'neutral',
  unverified: 'neutral',
  checks_passed: 'success',
};

export function verdictTone(verdict: EvidenceVerdict): VerdictTone {
  return VERDICT_TONES[verdict];
}

/** Runs that were skipped or neutral neither pass nor fail, as on the server. */
export function countChecks(runs: EvidenceCheck[]) {
  const counts = { passed: 0, failed: 0, pending: 0 };
  for (const { conclusion } of runs) {
    if (!conclusion) counts.pending += 1;
    else if (conclusion === 'success') counts.passed += 1;
    else if (conclusion !== 'skipped' && conclusion !== 'neutral')
      counts.failed += 1;
  }
  return counts;
}

export function countActions(actions: NonNullable<Evidence['actions']>) {
  return actions.counts.reduce((total, { count }) => total + count, 0);
}

/** `https://github.com/org/repo` as `org/repo`. */
export function repositoryName(repository: string) {
  return repository
    .replace(/^https:\/\/github\.com\//, '')
    .replace(/\.git$/, '');
}

/** The first characters of a hash or commit, enough to compare by eye. */
export function shortHash(hash: string) {
  return hash.slice(0, 7);
}
