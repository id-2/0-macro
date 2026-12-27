/**
 * The evidence behind an agent session's latest result, and a person's review
 * of it. Reading it makes the server look for news first, so a refetch is all
 * it takes to see a check that ended.
 */

import { throwOnErr } from '@core/util/result';
import { queryClient } from '@queries/client';
import { agentHarnessServiceClient } from '@service-agent-harness/client';
import type { ReviewAgentSessionEvidenceRequest } from '@service-agent-harness/generated/schemas';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { invalidateAgentSessionEvidence } from './changes-sync';
import { agentSessionEvidenceKeys } from './keys';

function agentSessionEvidenceQueryOptions(sessionId: string) {
  return queryOptions({
    queryKey: agentSessionEvidenceKeys.card(sessionId).queryKey,
    queryFn: () =>
      throwOnErr(() => agentHarnessServiceClient.getEvidence(sessionId)),
    retry: false,
    staleTime: 30_000,
  });
}

/** What is recorded about the session's latest result. */
export function useAgentSessionEvidenceQuery(sessionId: Accessor<string>) {
  return useQuery(() => agentSessionEvidenceQueryOptions(sessionId()));
}

/**
 * Record the signed-in person's decision on the result they were shown. The
 * server refuses it when the result has changed since; the card then refetches.
 */
export function useReviewAgentSessionEvidenceMutation() {
  return useMutation(() => ({
    retry: false,
    mutationFn: ({
      sessionId,
      ...review
    }: ReviewAgentSessionEvidenceRequest & { sessionId: string }) =>
      throwOnErr(() =>
        agentHarnessServiceClient.reviewEvidence(sessionId, review)
      ),
    onSuccess: async (card, { sessionId }) => {
      const { queryKey } = agentSessionEvidenceKeys.card(sessionId);
      // A read from before the review would overwrite it.
      await queryClient.cancelQueries({ queryKey, exact: true });
      queryClient.setQueryData(queryKey, card);
    },
    onError: (_error, { sessionId }) =>
      invalidateAgentSessionEvidence(sessionId),
  }));
}
