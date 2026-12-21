import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import type { ObjectLike } from '@core/util/result';
import type { SafeFetchInit } from '@core/util/safeFetch';
import type {
  ChatExportJob,
  SetupCapability,
  SetupClient,
  SetupConnections,
  SetupStatus,
} from './agent-setup';

const setupPath = `${SERVER_HOSTS['cognition-service']}/onboarding/agent`;

export class SetupRequestError extends Error {
  constructor(readonly status: number) {
    super(`Agent setup request failed (${status})`);
  }
}

async function read<T extends ObjectLike>(
  path: string,
  init: SafeFetchInit,
  personalSession = false
) {
  const result = await fetchWithToken<T, 'AGENT_SETUP_REJECTED'>(
    `${setupPath}${path}`,
    {
      ...init,
      personalSession,
      errorResponseHandler: async (response) => ({
        code: 'AGENT_SETUP_REJECTED',
        // Do not put provider/filename or other export data into fetch telemetry.
        message: String(response.status),
      }),
    }
  );
  if (result.isOk()) return result.value;
  const error = result.error[0];
  throw new SetupRequestError(
    error?.code === 'AGENT_SETUP_REJECTED' ? Number(error.message) : 0
  );
}

const get = <T extends ObjectLike>(
  path: string,
  signal: AbortSignal,
  personalSession = false
) => read<T>(path, { method: 'GET', signal }, personalSession);
const post = <T extends ObjectLike>(
  path: string,
  value: ObjectLike,
  signal: AbortSignal
) =>
  read<T>(path, { method: 'POST', body: JSON.stringify(value), signal }, true);

export const agentSetupApi = {
  status: (signal: AbortSignal) => get<SetupStatus>('', signal),
  start: (
    selection: { client?: SetupClient; capability?: SetupCapability },
    signal: AbortSignal
  ) => post<SetupStatus>('/start', selection, signal),
  rollback: (runId: string, signal: AbortSignal) =>
    post<SetupStatus>('/rollback', { runId }, signal),
  connections: (signal: AbortSignal) =>
    get<SetupConnections>('/connections', signal),
  latestExport: (runId: string, signal: AbortSignal) =>
    get<{ job: ChatExportJob | null }>(
      `/chat-export?${new URLSearchParams({ runId })}`,
      signal,
      true
    ),
  exportProgress: (jobId: string, signal: AbortSignal) =>
    get<ChatExportJob>(
      `/chat-export/${encodeURIComponent(jobId)}`,
      signal,
      true
    ),
  uploadExport: (
    runId: string,
    file: File,
    contentType: string,
    signal: AbortSignal
  ) =>
    read<ChatExportJob>(
      `/chat-export?${new URLSearchParams({ runId })}`,
      {
        method: 'POST',
        body: file,
        headers: { 'Content-Type': contentType },
        signal,
      },
      true
    ),
};
