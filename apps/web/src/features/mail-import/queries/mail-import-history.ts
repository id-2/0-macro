import { fireAndForget } from '@core/util/fireAndForget';
import { throwOnErr } from '@core/util/result';
import type { QueryAccount } from '@queries/auth/account-scope';
import { queryReadyGate } from '@queries/gate';
import type { TraceContext } from '@rox-one/observability';
import type { emailClient } from '@service-email/client';
import { type QueryClient, useInfiniteQuery } from '@tanstack/solid-query';
import type { MailImportHistory } from '../context/contracts';
import type { MailImportJob } from '../core/mail-import';
import { mailImportKeys } from './keys';
import {
  type MailImportHistoryData,
  type MailImportHistoryPage,
  toMailImportJob,
} from './mail-import-source';

type MailImportHistoryClient = Pick<typeof emailClient, 'listMailImports'>;

function selectMailImportJobs(data: MailImportHistoryData): MailImportJob[] {
  const jobs = new Map<string, MailImportJob>();
  // Preserve the server's keyset order and a receipt already in an earlier page.
  for (const page of data.pages) {
    for (const job of page.jobs) {
      if (!jobs.has(job.id)) jobs.set(job.id, job);
    }
  }
  return [...jobs.values()];
}

export function mailImportHistoryQueryOptions(
  account: QueryAccount,
  client: MailImportHistoryClient,
  assertAccount: (account: QueryAccount) => void,
  trace?: TraceContext
) {
  return {
    queryKey: mailImportKeys.historyPages(account.userId, account.session)
      .queryKey,
    initialPageParam: undefined,
    queryFn: async ({
      signal,
      pageParam,
    }: {
      signal: AbortSignal;
      pageParam: string | undefined;
    }): Promise<MailImportHistoryPage> => {
      signal.throwIfAborted();
      assertAccount(account);
      const request = () => client.listMailImports(signal, pageParam);
      const result = await throwOnErr(() =>
        trace ? trace.run(request) : request()
      );
      signal.throwIfAborted();
      assertAccount(account);
      return {
        jobs: result.jobs.map(toMailImportJob),
        nextCursor: result.next_cursor ?? null,
      };
    },
    getNextPageParam: (page: MailImportHistoryPage) =>
      page.nextCursor ?? undefined,
    select: selectMailImportJobs,
    retry: false,
    reconcile: 'id' as const,
  };
}

export function createMailImportHistory({
  account,
  client,
  queryClient,
  assertAccount,
  trace,
}: {
  account: QueryAccount;
  client: MailImportHistoryClient;
  queryClient: QueryClient;
  assertAccount: (account: QueryAccount) => void;
  trace?: TraceContext;
}): MailImportHistory {
  const query = useInfiniteQuery(
    () => mailImportHistoryQueryOptions(account, client, assertAccount, trace),
    () => queryClient
  );
  return {
    jobs: () => (queryReadyGate(query) ? query.data : []),
    loading: () => query.isPending,
    failed: () => query.isError && !query.isFetchNextPageError,
    fetching: () => query.isFetching,
    paused: () => query.isPaused,
    hasMore: () => query.hasNextPage,
    loadingMore: () => query.isFetchingNextPage,
    loadMoreFailed: () => query.isFetchNextPageError,
    refresh: () => {
      if (query.isFetching || query.isPaused) return;
      fireAndForget(query.refetch({ cancelRefetch: false }), 'mail-import');
    },
    loadMore: () => {
      if (!query.hasNextPage || query.isFetching || query.isPaused) return;
      fireAndForget(
        query.fetchNextPage({ cancelRefetch: false }),
        'mail-import'
      );
    },
  };
}
