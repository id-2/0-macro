import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import { emailClient } from '@service-email/client';
import { type QueryClient, queryOptions } from '@tanstack/solid-query';
import type { Result } from 'neverthrow';
import type { RequestFailure } from '../context/agent-requests-context';
import {
  decodeAnswerStatus,
  decodeObjectAccessRequests,
  type ObjectAccessRequest,
} from '../core/object-access';
import { agentRequestKeys } from './keys';
import {
  createStateRoutes,
  type RequestScope,
  requestPath,
} from './state-routes';

const ROOT = `${SERVER_HOSTS['document-storage-service']}/agent-requests/object-access/requests`;

/** Agents' open asks for access to the viewer's objects, newest first. */
export function objectAccessRequestsQueryOptions(scopeKey: string) {
  return queryOptions({
    queryKey: agentRequestKeys.objectAccess(scopeKey).queryKey,
    queryFn: async ({ signal }) =>
      decodeObjectAccessRequests(
        await throwOnErr(() =>
          fetchWithToken<unknown[]>(ROOT, { method: 'GET', signal })
        )
      ),
  });
}

/** The subject of one of the viewer's own messages; `''` when it has none. */
export function messageSubjectQueryOptions(
  scopeKey: string,
  messageId: string
) {
  return queryOptions({
    queryKey: agentRequestKeys.messageSubject(scopeKey, messageId).queryKey,
    queryFn: async () => {
      const message = await throwOnErr(() =>
        emailClient.getMessage({ message_id: messageId })
      );
      return message.subject ?? '';
    },
    retry: false,
  });
}

/**
 * Answers one request. An answer the server took, or one it says is already
 * settled or gone, takes the request off the list; any other failure leaves
 * it there to answer again. An approval makes a grant, so that list is read
 * again.
 */
export async function answerObjectAccessRequest(
  queryClient: Pick<QueryClient, 'invalidateQueries' | 'setQueryData'>,
  scopeKey: string,
  scope: RequestScope,
  requestId: string,
  approve: boolean
): Promise<Result<{ status: string }, RequestFailure>> {
  const routes = createStateRoutes({
    root: ROOT,
    headers: {},
    scope,
    decode: decodeAnswerStatus,
  });
  const result = await routes.call(
    approve
      ? 'agent_requests.object_access_approve'
      : 'agent_requests.object_access_deny',
    requestId,
    `${requestPath(requestId)}/${approve ? 'approve' : 'deny'}`,
    'POST',
    {}
  );

  const settled =
    result.isOk() || result.error === 'conflict' || result.error === 'gone';
  if (settled) {
    queryClient.setQueryData<ObjectAccessRequest[]>(
      agentRequestKeys.objectAccess(scopeKey).queryKey,
      (open) => open?.filter((request) => request.id !== requestId)
    );
    if (approve)
      fireAndForget(
        queryClient.invalidateQueries({
          queryKey: agentRequestKeys.objectAccessGrants(scopeKey).queryKey,
        }),
        'agent-object-access-grants'
      );
  }
  return result;
}
