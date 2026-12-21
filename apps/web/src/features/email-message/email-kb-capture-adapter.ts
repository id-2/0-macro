import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { Telemetry } from '@rox-one/observability';
import {
  buildEmailMessageKbPayload,
  buildEmailThreadKbPayload,
  type EmailKbMessageInput,
  saveEmailPayloadToKb,
} from './core/email-kb-capture';
import { createEmailKbRecord } from './queries/save-email-to-kb';

/** Save a single email message into the user's Knowledge Base Universal Inbox. */
export async function saveEmailMessageToKb(
  message: EmailKbMessageInput,
  fallbackSubject?: string
) {
  return Telemetry.span('email.save_message_to_kb', async (span) => {
    span.setAttr('email.message_id', message.db_id);
    const payload = buildEmailMessageKbPayload(message, fallbackSubject);
    return await saveEmailPayloadToKb(payload, {
      createRecord: createEmailKbRecord,
      onSuccess: () => {
        toast.success(t('entityActions.toastSavedToKb'));
      },
      onFailure: () => {
        span.error('Failed to save email message to Knowledge Base');
        toast.failure(t('entityActions.toastSaveToKbFailed'));
      },
    });
  });
}

/** Save an email thread into the user's Knowledge Base Universal Inbox. */
export async function saveEmailThreadToKb(params: {
  threadId?: string;
  title: string;
  messages: readonly EmailKbMessageInput[];
}) {
  return Telemetry.span('email.save_thread_to_kb', async (span) => {
    if (params.threadId) {
      span.setAttr('email.thread_id', params.threadId);
    }
    const payload = buildEmailThreadKbPayload({
      fallbackSubject: params.title,
      messages: params.messages,
    });
    return await saveEmailPayloadToKb(payload, {
      createRecord: createEmailKbRecord,
      onSuccess: () => {
        toast.success(t('entityActions.toastSavedToKb'));
      },
      onFailure: () => {
        span.error('Failed to save email thread to Knowledge Base');
        toast.failure(t('entityActions.toastSaveToKbFailed'));
      },
    });
  });
}
