import { anyAbortSignal } from '@core/util/abort-signal';
import { fireAndForget } from '@core/util/fireAndForget';
import { catchToResult, throwOnErr } from '@core/util/result';
import type { QueryAccount } from '@queries/auth/account-scope';
import type { TraceContext } from '@rox-one/observability';
import type { emailClient } from '@service-email/client';
import type {
  CreateImport,
  ImportItem,
  ImportItemReceipt,
  ImportJob,
  ImportRollbackReport,
  ImportState,
} from '@service-email/generated/schemas';
import type { InfiniteData, QueryClient, QueryKey } from '@tanstack/query-core';
import { err, ok, type Result } from 'neverthrow';
import { match } from 'ts-pattern';
import type { MailImportSource } from '../context/contracts';
import {
  applyMailImportReceipt,
  type MailImportFailure,
  type MailImportItem,
  type MailImportItemReceipt,
  type MailImportJob,
  type MailImportPlan,
  type MailImportRollback,
  type MailImportState,
} from '../core/mail-import';
import { mailImportKeys, mailImportMutationKeys } from './keys';

export type MailImportHistoryPage = {
  jobs: readonly MailImportJob[];
  nextCursor: string | null;
};

export type MailImportHistoryData = InfiniteData<
  MailImportHistoryPage,
  string | undefined
>;

type MailImportSourceDependencies = {
  account: QueryAccount;
  client: Pick<
    typeof emailClient,
    | 'createMailImport'
    | 'getMailImport'
    | 'controlMailImport'
    | 'uploadMailImportItem'
    | 'getMailImportItem'
    | 'previewMailImportRollback'
    | 'rollbackMailImport'
  >;
  queryClient: QueryClient;
  isCurrentAccount: (account: QueryAccount) => boolean;
  captureTrace: () => TraceContext;
};

type MailImportWrite =
  | { operation: 'create'; args: Parameters<MailImportSource['create']> }
  | { operation: 'control'; args: Parameters<MailImportSource['control']> }
  | { operation: 'upload'; args: Parameters<MailImportSource['upload']> }
  | { operation: 'rollback'; args: Parameters<MailImportSource['rollBack']> };

type MailImportWritten =
  | MailImportJob
  | MailImportItemReceipt
  | MailImportRollback;

async function receiveMailImport<E>(
  { account, queryClient, isCurrentAccount }: MailImportSourceDependencies,
  signal: AbortSignal,
  request: () => PromiseLike<Result<ImportJob, E>>
): Promise<Result<MailImportJob, MailImportFailure>> {
  if (signal.aborted || !isCurrentAccount(account))
    return err('request-failed');
  const result = await request();
  if (signal.aborted || !isCurrentAccount(account))
    return err('request-failed');
  if (result.isErr()) return err('request-failed');
  const job = toMailImportJob(result.value);
  if (
    !(await updateMailImportHistory(
      queryClient,
      mailImportKeys.historyPages(account.userId, account.session).queryKey,
      job,
      () => !signal.aborted && isCurrentAccount(account)
    ))
  )
    return err('request-failed');
  return ok(job);
}

async function receiveMailImportReceipt<E>(
  { account, queryClient, isCurrentAccount }: MailImportSourceDependencies,
  requested: { id: string; key: string },
  signal: AbortSignal,
  request: () => PromiseLike<Result<ImportItemReceipt, E>>
): Promise<Result<MailImportItemReceipt, MailImportFailure>> {
  if (signal.aborted || !isCurrentAccount(account))
    return err('request-failed');
  const result = await request();
  if (signal.aborted || !isCurrentAccount(account))
    return err('request-failed');
  if (result.isErr()) return err('request-failed');
  const receipt = toMailImportItemReceipt(result.value);
  // A receipt for anything but the requested occurrence must not touch cache.
  if (receipt.jobId !== requested.id || receipt.item.key !== requested.key)
    return err('request-failed');
  if (
    !(await updateMailImportHistoryItem(
      queryClient,
      mailImportKeys.historyPages(account.userId, account.session).queryKey,
      receipt,
      () => !signal.aborted && isCurrentAccount(account)
    ))
  )
    return err('request-failed');
  return ok(receipt);
}

/** The job itself is read afterwards, so a report never patches history. */
async function receiveMailImportRollback<E>(
  { account, isCurrentAccount }: MailImportSourceDependencies,
  id: string,
  signal: AbortSignal,
  request: () => PromiseLike<Result<ImportRollbackReport, E>>
): Promise<Result<MailImportRollback, MailImportFailure>> {
  if (signal.aborted || !isCurrentAccount(account))
    return err('request-failed');
  const result = await request();
  if (signal.aborted || !isCurrentAccount(account))
    return err('request-failed');
  if (result.isErr() || result.value.job_id !== id)
    return err('request-failed');
  return ok(toMailImportRollback(result.value));
}

function mailImportMutationOptions(
  dependencies: MailImportSourceDependencies,
  operation: MailImportWrite['operation']
) {
  const { account, client } = dependencies;
  return {
    mutationKey: mailImportMutationKeys.write(
      account.userId,
      account.session,
      operation
    ).mutationKey,
    // A write belongs to the explicit flow action, including when offline.
    // Reconnection must not replay an abandoned upload or control request.
    networkMode: 'always' as const,
    retry: false,
    mutationFn: ({
      write,
      trace,
    }: {
      write: MailImportWrite;
      trace: TraceContext;
    }) =>
      trace.run(() =>
        throwOnErr(async () => {
          const result = await match(write)
            .returnType<Promise<Result<MailImportWritten, MailImportFailure>>>()
            .with({ operation: 'create' }, ({ args: [plan, signal] }) =>
              receiveMailImport(dependencies, signal, () =>
                client.createMailImport(toMailImportRequest(plan), signal)
              )
            )
            .with({ operation: 'control' }, ({ args: [id, action, signal] }) =>
              receiveMailImport(dependencies, signal, () =>
                client.controlMailImport(id, { action }, signal)
              )
            )
            .with(
              { operation: 'upload' },
              ({ args: [id, key, file, signal] }) =>
                receiveMailImportReceipt(
                  dependencies,
                  { id, key },
                  signal,
                  () => client.uploadMailImportItem(id, key, file, signal)
                )
            )
            .with({ operation: 'rollback' }, ({ args: [id, signal] }) =>
              receiveMailImportRollback(dependencies, id, signal, () =>
                client.rollbackMailImport(id, signal)
              )
            )
            // A write this build doesn't know fails like a refused request.
            .exhaustive(async () => err('request-failed' as const));
          return result.mapErr((code) => [
            { code, message: 'Mail import request failed' },
          ]);
        })
      ),
  };
}

function mailImportJobQueryOptions(
  { account, client, isCurrentAccount }: MailImportSourceDependencies,
  id: string,
  flowSignal: AbortSignal,
  trace: TraceContext
) {
  return {
    queryKey: mailImportKeys.job(account.userId, account.session, id).queryKey,
    staleTime: 0,
    gcTime: 0,
    retry: false,
    networkMode: 'always' as const,
    queryFn: async ({ signal: querySignal }: { signal: AbortSignal }) => {
      const lifetime = new AbortController();
      const signal = anyAbortSignal([flowSignal, querySignal, lifetime.signal]);
      try {
        return await throwOnErr(async () => {
          signal.throwIfAborted();
          if (!isCurrentAccount(account))
            return err([
              {
                code: 'ACCOUNT_CHANGED',
                message: 'Mail import account changed',
              },
            ]);
          const result = await trace.run(() =>
            client.getMailImport(id, signal)
          );
          signal.throwIfAborted();
          if (!isCurrentAccount(account))
            return err([
              {
                code: 'ACCOUNT_CHANGED',
                message: 'Mail import account changed',
              },
            ]);
          return result;
        });
      } finally {
        // Release merged-signal listeners even when the read succeeds.
        lifetime.abort();
      }
    },
  };
}

export function createMailImportSource(
  dependencies: MailImportSourceDependencies
): MailImportSource {
  const { account, client, queryClient, isCurrentAccount } = dependencies;
  function write(
    operation: Extract<MailImportWrite, { operation: 'upload' }>
  ): Promise<Result<MailImportItemReceipt, 'request-failed'>>;
  function write(
    operation: Extract<MailImportWrite, { operation: 'rollback' }>
  ): Promise<Result<MailImportRollback, 'request-failed'>>;
  function write(
    operation: Extract<MailImportWrite, { operation: 'create' | 'control' }>
  ): Promise<Result<MailImportJob, 'request-failed'>>;
  async function write(
    operation: MailImportWrite
  ): Promise<Result<MailImportWritten, 'request-failed'>> {
    // Mutation execution yields before its request; keep the caller's phase.
    const trace = dependencies.captureTrace();
    const cache = queryClient.getMutationCache();
    const mutation = cache.build(
      queryClient,
      mailImportMutationOptions(dependencies, operation.operation)
    );
    try {
      const result = await catchToResult(() =>
        mutation.execute({ write: operation, trace })
      );
      return result.mapErr(() => 'request-failed' as const);
    } finally {
      // Do not retain file bodies or full receipts after an action settles.
      mutation.destroy();
      cache.remove(mutation);
    }
  }
  async function get(
    id: string,
    signal: AbortSignal
  ): ReturnType<MailImportSource['get']> {
    if (signal.aborted || !isCurrentAccount(account))
      return err('request-failed');
    const trace = dependencies.captureTrace();
    const options = mailImportJobQueryOptions(dependencies, id, signal, trace);
    // A reconciliation must not join a read begun before its preceding write.
    await queryClient.cancelQueries({
      queryKey: options.queryKey,
      exact: true,
    });
    return receiveMailImport(dependencies, signal, () =>
      catchToResult(() => queryClient.fetchQuery(options))
    );
  }
  async function item(
    id: string,
    key: string,
    signal: AbortSignal
  ): ReturnType<MailImportSource['item']> {
    const trace = dependencies.captureTrace();
    return receiveMailImportReceipt(dependencies, { id, key }, signal, () =>
      trace.run(() => client.getMailImportItem(id, key, signal))
    );
  }
  return {
    create: (...args) => write({ operation: 'create', args }),
    get,
    control: (...args) => write({ operation: 'control', args }),
    upload: (...args) => write({ operation: 'upload', args }),
    item,
    async previewRollback(id, signal) {
      const trace = dependencies.captureTrace();
      return receiveMailImportRollback(dependencies, id, signal, () =>
        trace.run(() => client.previewMailImportRollback(id, signal))
      );
    },
    rollBack: (...args) => write({ operation: 'rollback', args }),
  };
}

/**
 * Apply one occurrence receipt to an already loaded history row. It never
 * loads, inserts or invalidates history. Receipts are unordered, so a row's
 * job state changes only with a full read (create, control or the terminal
 * refresh); a receipt updates its occurrence alone.
 */
export async function updateMailImportHistoryItem(
  client: QueryClient,
  queryKey: QueryKey,
  receipt: MailImportItemReceipt,
  isCurrent: () => boolean
): Promise<boolean> {
  const patch = (history: MailImportHistoryData | undefined) => {
    let changed = false;
    const pages = history?.pages.map((page) => ({
      ...page,
      jobs: page.jobs.map((job) => {
        const applied =
          job.id === receipt.jobId && applyMailImportReceipt(job, receipt);
        if (!applied) return job;
        changed = true;
        return { ...applied, state: job.state };
      }),
    }));
    return history && pages && changed ? { ...history, pages } : undefined;
  };
  // An unrelated or mismatched receipt must not cancel a history read.
  if (!patch(client.getQueryData(queryKey))) return isCurrent();
  await client.cancelQueries({ queryKey, exact: true });
  if (!isCurrent()) return false;
  client.setQueryData<MailImportHistoryData>(queryKey, patch);
  return true;
}

/** A single receipt can update a known history, but cannot stand in for its list. */
export async function updateMailImportHistory(
  client: QueryClient,
  queryKey: QueryKey,
  job: MailImportJob,
  isCurrent: () => boolean
): Promise<boolean> {
  await client.cancelQueries({ queryKey, exact: true });
  if (!isCurrent()) return false;
  const known = client.getQueryData(queryKey) !== undefined;
  client.setQueryData<MailImportHistoryData>(queryKey, (previous) => {
    if (!previous || previous.pages.length === 0) return previous;
    const containsJob = previous.pages.some((page) =>
      page.jobs.some((entry) => entry.id === job.id)
    );
    return {
      ...previous,
      pages: previous.pages.map((page, index) => ({
        ...page,
        // Updating a loaded row must leave the page's cursor and position intact.
        // A newly created import joins the first page without dropping older pages.
        jobs:
          index === 0 && !containsJob
            ? [job, ...page.jobs]
            : page.jobs.map((entry) => (entry.id === job.id ? job : entry)),
      })),
    };
  });
  if (!known)
    fireAndForget(
      client.invalidateQueries({ queryKey, exact: true }),
      'mail-import'
    );
  return true;
}

function toMailImportState(state: ImportState): MailImportState {
  return match(state)
    .returnType<MailImportState>()
    .with(
      'planned',
      'running',
      'paused',
      'completed',
      'cancelled',
      (known) => known
    )
    .exhaustive(() => 'unavailable');
}

function toMailImportItem(item: ImportItem): MailImportItem {
  return {
    key: item.entry.key,
    filename: item.entry.filename,
    sha256: item.entry.sha256,
    size: item.entry.size,
    state: match(item.state)
      .returnType<MailImportItem['state']>()
      .with('pending', 'imported', 'failed', (state) => state)
      .exhaustive(() => 'unavailable'),
    threadId: item.thread_id ?? undefined,
    deleted: item.deleted,
    alreadyPresent: item.already_present,
    rollback:
      item.rollback == null
        ? undefined
        : match(item.rollback)
            .returnType<MailImportItem['rollback']>()
            .with('removed', 'kept', (outcome) => outcome)
            .exhaustive(() => 'unavailable'),
    error: item.error ?? undefined,
  };
}

export function toMailImportJob(job: ImportJob): MailImportJob {
  return {
    id: job.id,
    targetLinkId: job.target_link_id,
    state: toMailImportState(job.state),
    items: job.entries.map(toMailImportItem),
    fallbackReceivedAt: job.fallback_received_at,
    createdAt: job.created_at,
    origin:
      job.source == null
        ? undefined
        : match(job.source.kind)
            .returnType<MailImportJob['origin']>()
            .with('gmail', 'imap', (kind) => kind)
            .exhaustive(() => undefined),
    rolledBackAt: job.rolled_back_at ?? undefined,
  };
}

export function toMailImportRollback(
  report: ImportRollbackReport
): MailImportRollback {
  return {
    jobId: report.job_id,
    removable: report.removable,
    alreadyDeleted: report.already_deleted,
    alreadyPresent: report.already_present,
    kept: report.kept.map(({ key, filename }) => ({ key, filename })),
  };
}

export function toMailImportItemReceipt(
  receipt: ImportItemReceipt
): MailImportItemReceipt {
  return {
    jobId: receipt.job_id,
    targetLinkId: receipt.target_link_id,
    state: toMailImportState(receipt.job_state),
    item: toMailImportItem(receipt.item),
  };
}

export function toMailImportRequest(plan: MailImportPlan): CreateImport {
  return {
    id: plan.id,
    target_link_id: plan.targetLinkId,
    fallback_received_at: plan.fallbackReceivedAt,
    entries: plan.files.map((file) => ({
      ...file,
      received_at: null,
      is_read: true,
      is_starred: false,
      folders: [],
    })),
  };
}
