import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { type ObjectLike, throwOnErr } from '@core/util/result';
import { createQueryKeys } from '@lukemorales/query-key-factory';
import { queryClient } from '@queries/client';
import { useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import {
  decodeObjectAccessRequests,
  type ObjectAccessRequest,
} from '../core/object-access';

const keys = createQueryKeys('agent-object-access', {
  /** The viewer's own open requests; their id keeps two accounts apart. */
  open: (viewer: string) => ({ queryKey: [viewer] }),
});

const ROOT = `${SERVER_HOSTS['document-storage-service']}/agent-requests/object-access/requests`;

/** Agents' open asks for access to the viewer's objects, newest first. */
export function useObjectAccessRequests(viewer: Accessor<string>) {
  return useQuery(() => ({
    queryKey: keys.open(viewer()).queryKey,
    queryFn: async ({ signal }) =>
      decodeObjectAccessRequests(
        await throwOnErr(() =>
          fetchWithToken<unknown[]>(ROOT, { method: 'GET', signal })
        )
      ),
  }));
}

/**
 * Approves or denies one request. Approval grants what was asked for the
 * request's task only; either way it leaves the list.
 */
export function useAnswerObjectAccessRequest(viewer: Accessor<string>) {
  return useMutation(() => ({
    mutationFn: (answer: { id: string; approve: boolean }) =>
      throwOnErr(() =>
        fetchWithToken<ObjectLike>(
          `${ROOT}/${encodeURIComponent(answer.id)}/${answer.approve ? 'approve' : 'deny'}`,
          {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: answer.approve ? '{}' : undefined,
          }
        )
      ),
    onSettled: (_, __, answer) =>
      queryClient.setQueryData<ObjectAccessRequest[]>(
        keys.open(viewer()).queryKey,
        (open) => open?.filter((request) => request.id !== answer.id)
      ),
  }));
}
