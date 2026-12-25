import { queryClient } from '@queries/client';
import { agentSessionChangesKeys, agentSessionEvidenceKeys } from './keys';
import { refreshAgentSessionLists } from './list-sync';
import type { AgentSessionChangesEvent } from './realtime-protocol';

/**
 * A session's changes moved on the server. The event carries no body, so
 * the summary refetches; the patch query is keyed by changeset id and a new
 * capture simply reads a new key.
 */
export async function handleAgentSessionChanges(
  event: AgentSessionChangesEvent
): Promise<void> {
  await Promise.all([
    invalidateAgentSessionChanges(event.agentSessionId),
    invalidateAgentSessionEvidence(event.agentSessionId),
    refreshAgentSessionLists(event.agentSessionId),
  ]);
}

/** Drop and refetch one session's changes summary. */
export async function invalidateAgentSessionChanges(
  sessionId: string
): Promise<void> {
  const filters = {
    queryKey: agentSessionChangesKeys.summary(sessionId).queryKey,
    exact: true,
  };
  await queryClient.cancelQueries(filters);
  await queryClient.invalidateQueries(filters);
}

/** Refetch the evidence behind one session's result. */
export async function invalidateAgentSessionEvidence(
  sessionId: string
): Promise<void> {
  await queryClient.invalidateQueries({
    queryKey: agentSessionEvidenceKeys.card(sessionId).queryKey,
    exact: true,
  });
}
