import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import {
  assertQueryAccount,
  isCurrentQueryAccount,
  type QueryAccount,
} from '@queries/auth/account-scope';
import { queryClient } from '@queries/client';
import { queryReadyGate } from '@queries/gate';
import type { TraceContext } from '@rox-one/observability';
import { emailClient } from '@service-email/client';
import { useQuery } from '@tanstack/solid-query';
import { err, ok, type Result } from 'neverthrow';
import type { MailImportHistory, MailImportSource } from './context/contracts';
import type { MailImportFailure, MailImportJob } from './core/mail-import';
import { mailImportKeys } from './queries/keys';
import {
  toMailImportJob,
  toMailImportRequest,
} from './queries/mail-import-source';

function historyQueryOptions(account: QueryAccount, trace?: TraceContext) {
  return {
    queryKey: mailImportKeys.history(account.userId, account.session).queryKey,
    queryFn: async ({ signal }: { signal: AbortSignal }) => {
      assertQueryAccount(account);
      const request = () => emailClient.listMailImports(signal);
      const result = await throwOnErr(() =>
        trace ? trace.run(request) : request()
      );
      assertQueryAccount(account);
      return result.jobs.map(toMailImportJob);
    },
    retry: false,
    reconcile: 'id' as const,
  };
}

export function useMailImportHistory(account: QueryAccount): MailImportHistory {
  const trace = useFlowTrace();
  const query = useQuery(() => historyQueryOptions(account, trace));
  return {
    jobs: () => (queryReadyGate(query) ? query.data : []),
    loading: () => query.isPending,
    failed: () => query.isError,
    refresh: () => fireAndForget(query.refetch(), 'mail-import'),
  };
}

/** Credentials and archive bodies pass through the existing authenticated transport. */
export function createMailImportSource(
  account: QueryAccount
): MailImportSource {
  async function receive(
    signal: AbortSignal,
    request: () => ReturnType<typeof emailClient.getMailImport>
  ): Promise<Result<MailImportJob, MailImportFailure>> {
    if (signal.aborted || !isCurrentQueryAccount(account))
      return err('request-failed');
    const result = await request();
    if (signal.aborted || !isCurrentQueryAccount(account))
      return err('request-failed');
    if (result.isErr()) return err('request-failed');
    const job = toMailImportJob(result.value);
    queryClient.setQueryData<readonly MailImportJob[]>(
      mailImportKeys.history(account.userId, account.session).queryKey,
      (previous) =>
        [job, ...(previous ?? []).filter((entry) => entry.id !== job.id)].sort(
          (left, right) => right.createdAt.localeCompare(left.createdAt)
        )
    );
    return ok(job);
  }
  return {
    create: (plan, signal) =>
      receive(signal, () =>
        emailClient.createMailImport(toMailImportRequest(plan), signal)
      ),
    get: (id, signal) =>
      receive(signal, () => emailClient.getMailImport(id, signal)),
    control: (id, action, signal) =>
      receive(signal, () =>
        emailClient.controlMailImport(id, { action }, signal)
      ),
    upload: (id, key, file, signal) =>
      receive(signal, () =>
        emailClient.uploadMailImportItem(id, key, file, signal)
      ),
  };
}

import { useFlowTrace } from '@app/observability/flow';
