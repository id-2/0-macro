import '../../../src/index.css';
import { EvidenceCard } from '@app/features/agent-evidence/components/evidence-card';
import type {
  Evidence,
  EvidenceGroup,
} from '@app/features/agent-evidence/core/evidence';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';

const GROUPS: EvidenceGroup[] = [
  'source',
  'instructions',
  'executor',
  'access',
  'actions',
  'changes',
  'checks',
  'review',
  'integrity',
];

/** A result with every check green that also edited its own instructions. */
const RULES_CHANGED: Evidence = {
  setup: {
    model: 'example-model',
    harness: 'macrod',
    compute: 'default',
    taskId: 'task-1',
    instructionsSha256: 'a1b2c3d4e5f6',
  },
  changes: {
    changesetId: '00000000-0000-7000-8000-000000000001',
    repository: 'https://github.com/example/app',
    baseSha: '1111111aaaa',
    headSha: '2222222bbbb',
    additions: 42,
    deletions: 7,
    filesTotal: 3,
    rules: 'changed',
    changedRulePaths: ['CLAUDE.md', '.github/workflows/checks.yml'],
  },
  actions: { counts: [{ count: 4 }, { count: 1 }], truncated: false },
  checks: {
    runs: [
      { name: 'build', conclusion: 'success' },
      { name: 'test', conclusion: 'success' },
    ],
  },
  integrity: { intact: true },
  missing: [
    { group: 'access', reason: 'not_supported' },
    { group: 'review', reason: 'not_recorded' },
  ],
  verdict: 'review_required',
};

const NOTHING_RECORDED: Evidence = {
  missing: GROUPS.map((group) => ({ group, reason: 'not_recorded' })),
  verdict: 'tampered',
};

function Fixture() {
  const [evidence, setEvidence] = createSignal(RULES_CHANGED);
  return (
    <div class="flex w-80 max-w-full flex-col gap-6 bg-panel p-4">
      <section aria-label="Rules changed">
        <EvidenceCard
          evidence={evidence()}
          reviewerName="Reviewer"
          reviewing={false}
          onReview={(_changesetId, decision) =>
            setEvidence((current) => ({
              ...current,
              review: { reviewer: 'reviewer', decision },
              missing: current.missing.filter(
                ({ group }) => group !== 'review'
              ),
              verdict: decision,
            }))
          }
        />
      </section>
      <section aria-label="Nothing recorded">
        <EvidenceCard
          evidence={NOTHING_RECORDED}
          reviewerName=""
          reviewing={false}
        />
      </section>
    </div>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing fixture root');
render(() => <Fixture />, root);
