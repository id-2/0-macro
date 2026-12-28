import {
  AdditiveSlot,
  ExclusiveSlot,
} from '@app/lib/extension-host/views/extension-slot';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import type { ToolApprovalAnswerDto } from '@service-agent-harness/generated/schemas';
import { useOptionalAgentSession } from '../context/AgentSessionContext';
import type { HeldToolApproval } from '../primitives/create-tool-approval-controller';
import {
  describeStandingApproval,
  describeToolCall,
  possessive,
  yours,
} from '../state/tool-approval-wording';
import { ToolApprovalCard } from '../ui/ToolApprovalCard';

/** A held tool call above the composer, said as what the agent wants to do. */
export function ToolApprovalRequest(props: { request: HeldToolApproval }) {
  const session = useOptionalAgentSession();
  const name = (userId: string | null | undefined) =>
    userId ? (session?.displayName(userId) ?? userId) : undefined;
  const approvals = () => session?.toolApprovals;
  const owner = () =>
    name(session?.session()?.ownerId) ?? t('agentSession.sessionOwner');
  const server = () => ({
    slug: props.request.serverSlug,
    name: props.request.serverName,
  });
  const whose = () =>
    approvals()?.canApprove() ? yours() : possessive(owner());
  const action = () =>
    describeToolCall(server(), props.request.toolName, whose());
  // Only a person can be remembered, not a bot acting on nobody's behalf.
  const standing = () =>
    props.request.requestedBy
      ? describeStandingApproval(server(), props.request.toolName, whose())
      : undefined;
  const answer = (value: ToolApprovalAnswerDto) =>
    fireAndForget(
      approvals()?.answer(props.request.approvalId, value),
      'agent-interactions'
    );
  // Package details sit beside the card, never inside it: a package that
  // fails leaves the host's Approve and Deny where they are.
  return (
    <>
      <ToolApprovalCard
        action={action()}
        standing={standing()}
        requester={name(props.request.requestedBy)}
        ownTurn={
          !!props.request.requestedBy &&
          props.request.requestedBy === session?.session()?.ownerId
        }
        owner={owner()}
        canApprove={approvals()?.canApprove() === true}
        canCancel={approvals()?.canCancel() === true}
        disabled={approvals()?.answering(props.request.approvalId)}
        onApprove={() => answer('approve')}
        onApproveAlways={() => answer('approve_and_remember')}
        onDeny={() => answer('deny')}
        onCancel={() => answer('cancel')}
      />
      <ExclusiveSlot
        slot="pending-interaction"
        qualifier="tool-approval"
        props={{
          sessionId: session?.session()?.id,
          requestId: props.request.approvalId,
          kind: 'tool-approval',
          toolName: props.request.toolName,
          summary: action(),
        }}
        builtin={() => null}
      />
      <AdditiveSlot
        slot="approval-detail"
        props={{
          sessionId: session?.session()?.id,
          requestId: props.request.approvalId,
          toolName: props.request.toolName,
          summary: action(),
        }}
      />
    </>
  );
}
