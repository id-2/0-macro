import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { throwOnErr } from '@core/util/result';
import { Telemetry } from '@rox-one/observability';
import { type QueryClient, queryOptions } from '@tanstack/solid-query';
import type { ObjectKind } from '../core/object-access';
import {
  type AgentReadLevel,
  decodeDefaults,
  decodeDenials,
  decodeGrants,
  type ObjectAccessDefault,
  type ObjectAccessGrant,
  withLevel,
} from '../core/object-access-settings';
import { agentRequestKeys } from './keys';

const ROOT = `${SERVER_HOSTS['document-storage-service']}/agent-requests/object-access`;
const SHOWN_DENIALS = 20;

function read<T>(path: string, decode: (body: unknown) => T) {
  return async ({ signal }: { signal: AbortSignal }) =>
    decode(
      await throwOnErr(() =>
        fetchWithToken<unknown[]>(`${ROOT}${path}`, { method: 'GET', signal })
      )
    );
}

/** The levels the viewer set for agents; an agent without one is not in it. */
export const objectAccessDefaultsQueryOptions = (scopeKey: string) =>
  queryOptions({
    queryKey: agentRequestKeys.objectAccessDefaults(scopeKey).queryKey,
    queryFn: read('/defaults', decodeDefaults),
  });

/** What the viewer approved and has not taken back, newest first. */
export const objectAccessGrantsQueryOptions = (scopeKey: string) =>
  queryOptions({
    queryKey: agentRequestKeys.objectAccessGrants(scopeKey).queryKey,
    queryFn: read('/grants', decodeGrants),
  });

/** The latest times an agent was refused one of the viewer's objects. */
export const objectAccessDenialsQueryOptions = (scopeKey: string) =>
  queryOptions({
    queryKey: agentRequestKeys.objectAccessDenials(scopeKey).queryKey,
    queryFn: read(`/denials?limit=${SHOWN_DENIALS}`, decodeDenials),
  });

/** Whether the server took a write that answers with no body. */
async function write(name: string, path: string, init: RequestInit) {
  return Telemetry.span(name, async (span) => {
    const result = await fetchWithToken<null>(`${ROOT}${path}`, {
      ...init,
      headers: { 'Content-Type': 'application/json' },
      retry: { maxTries: 1 },
    });
    if (result.isErr()) {
      span.setAttr('agent_requests.failure', result.error[0]?.code ?? 'failed');
      span.error(`${name} failed`);
    }
    return result.isOk();
  });
}

/** Sets what an agent may read of a kind; false when it was not saved. */
export async function setObjectAccessLevel(
  queryClient: Pick<QueryClient, 'cancelQueries' | 'setQueryData'>,
  scopeKey: string,
  agentId: string,
  objectKind: ObjectKind,
  level: AgentReadLevel
): Promise<boolean> {
  const saved = await write('agent_requests.object_access_level', '/defaults', {
    method: 'PUT',
    body: JSON.stringify({
      agentId,
      objectKind,
      level,
      externalModel: level === 'read_content',
    }),
  });
  if (!saved) return false;
  const { queryKey } = agentRequestKeys.objectAccessDefaults(scopeKey);
  // A read that began before the save would put the old level back.
  await queryClient.cancelQueries({ queryKey });
  queryClient.setQueryData<ObjectAccessDefault[]>(
    queryKey,
    (defaults) =>
      defaults && withLevel(defaults, { agentId, objectKind, level })
  );
  return true;
}

/** Takes back one grant; false when it may still be live. */
export async function revokeObjectAccessGrant(
  queryClient: Pick<QueryClient, 'cancelQueries' | 'setQueryData'>,
  scopeKey: string,
  grantId: string
): Promise<boolean> {
  const revoked = await write(
    'agent_requests.object_access_revoke',
    `/grants/${encodeURIComponent(grantId)}`,
    { method: 'DELETE' }
  );
  if (!revoked) return false;
  const { queryKey } = agentRequestKeys.objectAccessGrants(scopeKey);
  await queryClient.cancelQueries({ queryKey });
  queryClient.setQueryData<ObjectAccessGrant[]>(queryKey, (grants) =>
    grants?.filter((grant) => grant.id !== grantId)
  );
  return true;
}
