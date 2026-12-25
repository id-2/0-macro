import { t } from '@app/lib/i18n';
import { SidePanel } from '@components/app/side-panel';
import { toast } from '@core/component/Toast/Toast';
import { getDisplayName, tryRoxId } from '@core/user';
import {
  useAgentSessionEvidenceQuery,
  useReviewAgentSessionEvidenceMutation,
} from '@queries/agent-session/evidence';
import { Show } from 'solid-js';
import { EvidenceCard } from '../components/evidence-card';
import { type Evidence, hasSomethingToShow } from '../core/evidence';

/**
 * What the session's latest result rests on, as a side-panel section. Hidden
 * until there is a result.
 */
export function AgentEvidenceSection(props: {
  sessionId: string;
  canReview: boolean;
}) {
  const query = useAgentSessionEvidenceQuery(() => props.sessionId);
  const review = useReviewAgentSessionEvidenceMutation();
  // Reading `data` while pending would suspend the panel.
  const evidence = (): Evidence | undefined => {
    const data = query.isPending ? undefined : query.data;
    return data && hasSomethingToShow(data) ? data : undefined;
  };

  const reviewerName = () =>
    getDisplayName(tryRoxId(evidence()?.review?.reviewer ?? ''));

  return (
    <Show when={evidence()}>
      {(evidence) => (
        <SidePanel.Section
          id="evidence"
          title={t('agentEvidence.title')}
          defaultOpen
          order={18}
        >
          <EvidenceCard
            evidence={evidence()}
            reviewerName={reviewerName()}
            reviewing={review.isPending}
            onReview={
              props.canReview
                ? (changesetId, decision) =>
                    review.mutate(
                      { sessionId: props.sessionId, changesetId, decision },
                      {
                        onError: () =>
                          toast.failure(t('agentEvidence.reviewFailed')),
                      }
                    )
                : undefined
            }
          />
        </SidePanel.Section>
      )}
    </Show>
  );
}
