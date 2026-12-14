import { fireAndForget } from '@core/util/fireAndForget';
import type { CreateImport, ImportJob } from '@service-email/generated/schemas';
import type { QueryClient, QueryKey } from '@tanstack/query-core';
import { match } from 'ts-pattern';
import type {
  MailImportJob,
  MailImportPlan,
  MailImportState,
} from '../core/mail-import';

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
  client.setQueryData<readonly MailImportJob[]>(queryKey, (previous) =>
    previous === undefined
      ? undefined
      : [job, ...previous.filter((entry) => entry.id !== job.id)].sort(
          (left, right) => right.createdAt.localeCompare(left.createdAt)
        )
  );
  if (!known)
    fireAndForget(
      client.invalidateQueries({ queryKey, exact: true }),
      'mail-import'
    );
  return true;
}

export function toMailImportJob(job: ImportJob): MailImportJob {
  return {
    id: job.id,
    targetLinkId: job.target_link_id,
    state: match(job.state)
      .returnType<MailImportState>()
      .with(
        'planned',
        'running',
        'paused',
        'completed',
        'cancelled',
        (state) => state
      )
      .exhaustive(() => 'unavailable'),
    items: job.entries.map((item) => ({
      key: item.entry.key,
      filename: item.entry.filename,
      sha256: item.entry.sha256,
      size: item.entry.size,
      state: match(item.state)
        .returnType<MailImportJob['items'][number]['state']>()
        .with('pending', 'imported', 'failed', (state) => state)
        .exhaustive(() => 'unavailable'),
      threadId: item.thread_id ?? undefined,
      deleted: item.deleted,
      error: item.error ?? undefined,
    })),
    fallbackReceivedAt: job.fallback_received_at,
    createdAt: job.created_at,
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
