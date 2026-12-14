import type { CreateImport, ImportJob } from '@service-email/generated/schemas';
import { match } from 'ts-pattern';
import type {
  MailImportJob,
  MailImportPlan,
  MailImportState,
} from '../core/mail-import';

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
