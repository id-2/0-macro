import { getDisplayName, tryRoxId } from '@core/user';
import { EvidenceSection } from './views/evidence-section';

/** The evidence section, with reviewers named as elsewhere in the app. */
export function AgentEvidenceSection(props: {
  sessionId: string;
  canReview: boolean;
}) {
  return (
    <EvidenceSection
      sessionId={props.sessionId}
      canReview={props.canReview}
      displayName={(userId) => getDisplayName(tryRoxId(userId))}
    />
  );
}
