import { invalidateKbAll } from '@app/features/kb/queries/use-kb';
import { throwOnErr } from '@core/util/result';
import { storageServiceClient } from '@service-storage/client';
import type { KbRecordSummary } from '@service-storage/generated/schemas/kbRecordSummary';
import type { EmailKbRecordPayload } from '../core/email-kb-capture';

/** Persist an email capture payload into the user's Knowledge Base Universal Inbox. */
export async function createEmailKbRecord(
  payload: EmailKbRecordPayload
): Promise<KbRecordSummary> {
  const created = await throwOnErr(() =>
    storageServiceClient.kb.createRecord(payload)
  );
  await invalidateKbAll();
  return created;
}
