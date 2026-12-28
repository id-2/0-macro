import {
  type SuggestedEdit,
  type SuggestedEditDecision,
  suggestedEditsClient,
} from '@service-storage/suggested-edits';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { queryClient } from '../client';
import { messageKeys } from './keys';

function suggestedEditsQueryOptions(
  documentId: string,
  rootId: string,
  enabled: boolean
) {
  return queryOptions({
    queryKey: messageKeys.suggestedEdits(documentId, rootId).queryKey,
    queryFn: () => suggestedEditsClient.list(documentId, rootId),
    enabled,
    // A focus soon after the last load asks nothing: a document can hold many
    // discussions, each with its own request.
    staleTime: 30_000,
    refetchOnWindowFocus: true,
  });
}

/**
 * The edits suggested in a discussion. Decisions are not pushed, so another
 * person's shows when the window is focused again or a reply arrives.
 */
export function useSuggestedEditsQuery(
  documentId: Accessor<string>,
  rootId: Accessor<string>,
  enabled: Accessor<boolean>
) {
  return useQuery(
    () => suggestedEditsQueryOptions(documentId(), rootId(), enabled()),
    () => queryClient
  );
}

/** Reload a discussion's suggestions, if they are on screen. */
export function invalidateSuggestedEdits(documentId: string, rootId: string) {
  return queryClient.invalidateQueries({
    queryKey: messageKeys.suggestedEdits(documentId, rootId).queryKey,
  });
}

/**
 * Accept or reject one. A refusal reloads them: something else was decided.
 * `onRefused` runs even when the discussion was closed in the meantime.
 */
export function useDecideSuggestedEditMutation(
  onRefused: (error: unknown) => void
) {
  return useMutation(
    () => ({
      mutationFn: (input: {
        documentId: string;
        rootId: string;
        messageId: string;
        decision: SuggestedEditDecision;
      }) =>
        suggestedEditsClient.decide(
          input.documentId,
          input.messageId,
          input.decision
        ),
      onSuccess: (decided, input) => {
        queryClient.setQueryData<SuggestedEdit[]>(
          messageKeys.suggestedEdits(input.documentId, input.rootId).queryKey,
          (edits) =>
            edits?.map((edit) =>
              edit.messageId === decided.messageId ? decided : edit
            )
        );
      },
      onError: onRefused,
      onSettled: (_decided, _error, input) =>
        invalidateSuggestedEdits(input.documentId, input.rootId),
    }),
    () => queryClient
  );
}
