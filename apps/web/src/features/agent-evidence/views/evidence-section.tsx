import { t } from '@app/lib/i18n';
import { beginInteraction, usePending } from '@app/observability/flow';
import { SidePanel } from '@components/app/side-panel';
import { toast } from '@core/component/Toast/Toast';
import {
  useAgentSessionEvidenceQuery,
  useReviewAgentSessionEvidenceMutation,
} from '@queries/agent-session/evidence';
import { type JSX, Match, Switch } from 'solid-js';
import { EvidenceCard } from '../components/evidence-card';
import {
  type Evidence,
  type EvidenceDecision,
  hasSomethingToShow,
} from '../core/evidence';

/**
 * What the session's latest result rests on, as a side-panel section. Hidden
 * until there is a result.
 */
export function EvidenceSection(props: {
  sessionId: string;
  canReview: boolean;
  /** What to call the person with this user id. */
  displayName: (userId: string) => string;
}) {
  const query = useAgentSessionEvidenceQuery(() => props.sessionId);
  const review = useReviewAgentSessionEvidenceMutation();
  usePending('agent.evidence', () => query.isPending);
  // Reading `data` while pending would suspend the panel, and after a failed
  // first load would throw. A failed refetch keeps the card.
  const evidence = (): Evidence | undefined => {
    const data =
      query.isPending || query.isLoadingError ? undefined : query.data;
    return data && hasSomethingToShow(data) ? data : undefined;
  };

  const reviewerName = () => {
    const reviewer = evidence()?.review?.reviewer;
    return reviewer ? props.displayName(reviewer) : '';
  };

  const onReview = (changesetId: string, decision: EvidenceDecision) => {
    const interaction = beginInteraction('agent.evidence.review', {
      attributes: { 'agent.session.id': props.sessionId, decision },
    });
    review.mutate(
      { sessionId: props.sessionId, changesetId, decision },
      {
        onError: () => toast.failure(t('agentEvidence.reviewFailed')),
        onSettled: () => interaction.end(),
      }
    );
  };

  return (
    <Switch>
      <Match when={query.isLoadingError}>
        <Section>
          <p class="text-xs text-ink-muted">{t('agentEvidence.loadFailed')}</p>
        </Section>
      </Match>
      <Match when={evidence()}>
        {(evidence) => (
          <Section>
            <EvidenceCard
              evidence={evidence()}
              reviewerName={reviewerName()}
              reviewing={review.isPending}
              onReview={props.canReview ? onReview : undefined}
            />
          </Section>
        )}
      </Match>
    </Switch>
  );
}

function Section(props: { children: JSX.Element }) {
  return (
    <SidePanel.Section
      id="evidence"
      title={t('agentEvidence.title')}
      defaultOpen
      order={18}
    >
      {props.children}
    </SidePanel.Section>
  );
}
