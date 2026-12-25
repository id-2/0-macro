import { DiffCounts } from '@app/components/diff-view';
import { type TranslationKey, t } from '@app/lib/i18n';
import { SidePanel } from '@components/app/side-panel';
import { Button } from '@ui';
import { cn } from '@ui/utils/classname';
import { For, type JSX, Show } from 'solid-js';
import {
  countActions,
  countChecks,
  type Evidence,
  type EvidenceDecision,
  type EvidenceGroup,
  type EvidenceMissingReason,
  type EvidenceVerdict,
  missingReason,
  repositoryName,
  shortHash,
  verdictTone,
} from '../core/evidence';

const GROUP_LABELS: Record<EvidenceGroup, TranslationKey> = {
  source: 'agentEvidence.groupSource',
  instructions: 'agentEvidence.groupInstructions',
  executor: 'agentEvidence.groupExecutor',
  access: 'agentEvidence.groupAccess',
  actions: 'agentEvidence.groupActions',
  changes: 'agentEvidence.groupChanges',
  checks: 'agentEvidence.groupChecks',
  review: 'agentEvidence.groupReview',
  integrity: 'agentEvidence.groupIntegrity',
};

const MISSING_LABELS: Record<EvidenceMissingReason, TranslationKey> = {
  not_recorded: 'agentEvidence.missingNotRecorded',
  not_supported: 'agentEvidence.missingNotSupported',
};

const VERDICT_LABELS: Record<EvidenceVerdict, TranslationKey> = {
  tampered: 'agentEvidence.verdictTampered',
  no_result: 'agentEvidence.verdictNoResult',
  changes_requested: 'agentEvidence.verdictChangesRequested',
  approved: 'agentEvidence.verdictApproved',
  review_required: 'agentEvidence.verdictReviewRequired',
  checks_failed: 'agentEvidence.verdictChecksFailed',
  checks_pending: 'agentEvidence.verdictChecksPending',
  unverified: 'agentEvidence.verdictUnverified',
  checks_passed: 'agentEvidence.verdictChecksPassed',
};

/** What an agent's result rests on, all nine groups answered for. */
export function EvidenceCard(props: {
  evidence: Evidence;
  reviewerName: string;
  /** Record a decision on this result; absent when the viewer may not. */
  onReview?: (changesetId: string, decision: EvidenceDecision) => void;
  reviewing: boolean;
}) {
  const setup = () => props.evidence.setup;
  const changes = () => props.evidence.changes;

  return (
    <div class="flex flex-col gap-2 text-xs">
      <Verdict evidence={props.evidence} />
      <SidePanel.Grid>
        <Group evidence={props.evidence} group="source">
          {repositoryName(changes()?.repository ?? '')}{' '}
          <Hash value={changes()?.baseSha} />
        </Group>
        <Group evidence={props.evidence} group="instructions">
          <Show
            when={setup()?.instructionsSha256}
            fallback={t('agentEvidence.taskOnly')}
          >
            {(hash) => <Hash value={hash()} />}
          </Show>
        </Group>
        <Group evidence={props.evidence} group="executor">
          {setup()?.model} · {setup()?.harness} · {setup()?.compute}
        </Group>
        <Group evidence={props.evidence} group="access" />
        <Group evidence={props.evidence} group="actions">
          <Show when={props.evidence.actions}>
            {(actions) =>
              t(
                actions().truncated
                  ? 'agentEvidence.actionCountAtLeast'
                  : 'agentEvidence.actionCount',
                { count: countActions(actions()) }
              )
            }
          </Show>
        </Group>
        <Group evidence={props.evidence} group="changes">
          <Show when={changes()}>
            {(result) => (
              <>
                {t('agentEvidence.fileCount', { count: result().filesTotal })}{' '}
                <DiffCounts
                  additions={result().additions}
                  deletions={result().deletions}
                />{' '}
                <Hash value={result().headSha} />
              </>
            )}
          </Show>
        </Group>
        <Group evidence={props.evidence} group="checks">
          <Show when={props.evidence.checks}>
            {(checks) =>
              t('agentEvidence.checkCounts', countChecks(checks().runs))
            }
          </Show>
        </Group>
        <Group evidence={props.evidence} group="review">
          {t(
            props.evidence.review?.decision === 'approved'
              ? 'agentEvidence.approvedBy'
              : 'agentEvidence.changesRequestedBy',
            { name: props.reviewerName }
          )}
        </Group>
        <Group evidence={props.evidence} group="integrity">
          {t(
            props.evidence.integrity?.intact
              ? 'agentEvidence.intact'
              : 'agentEvidence.broken'
          )}
        </Group>
      </SidePanel.Grid>
      {/* A record that was altered cannot carry a decision. */}
      <Show
        when={
          props.onReview && props.evidence.verdict !== 'tampered' && changes()
        }
      >
        {(result) => (
          <div class="flex flex-wrap gap-2">
            <Button
              size="xs"
              variant="secondary"
              disabled={props.reviewing}
              onClick={() => props.onReview?.(result().changesetId, 'approved')}
            >
              {t('agentEvidence.approve')}
            </Button>
            <Button
              size="xs"
              variant="ghost"
              disabled={props.reviewing}
              onClick={() =>
                props.onReview?.(result().changesetId, 'changes_requested')
              }
            >
              {t('agentEvidence.requestChanges')}
            </Button>
          </div>
        )}
      </Show>
    </div>
  );
}

/** The verdict, and the rule files behind it when the agent changed any. */
function Verdict(props: { evidence: Evidence }) {
  const tone = () => verdictTone(props.evidence.verdict);
  return (
    <div class="flex flex-col gap-1" role="status">
      <span
        class={cn('font-medium text-ink', {
          'text-success-ink': tone() === 'success',
          'text-alert-ink': tone() === 'alert',
          'text-failure-ink': tone() === 'failure',
        })}
      >
        {t(VERDICT_LABELS[props.evidence.verdict])}
      </span>
      <Show when={props.evidence.changes?.rules === 'changed'}>
        <span class="text-ink-muted">{t('agentEvidence.rulesChanged')}</span>
        <ul>
          <For each={props.evidence.changes?.changedRulePaths}>
            {(path) => <li class="font-mono break-all text-ink">{path}</li>}
          </For>
        </ul>
      </Show>
      <Show when={props.evidence.changes?.rules === 'unknown'}>
        <span class="text-ink-muted">{t('agentEvidence.rulesUnknown')}</span>
      </Show>
    </div>
  );
}

function Group(props: {
  evidence: Evidence;
  group: EvidenceGroup;
  children?: JSX.Element;
}) {
  return (
    <SidePanel.Row label={t(GROUP_LABELS[props.group])}>
      <Show
        when={missingReason(props.evidence, props.group)}
        fallback={<span class="wrap-anywhere">{props.children}</span>}
      >
        {(reason) => (
          <span class="wrap-anywhere text-ink-muted">
            {t(MISSING_LABELS[reason()])}
          </span>
        )}
      </Show>
    </SidePanel.Row>
  );
}

function Hash(props: { value?: string | null }) {
  return (
    <Show when={props.value}>
      {(value) => (
        <span class="font-mono text-ink-muted">{shortHash(value())}</span>
      )}
    </Show>
  );
}
