import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { queryClient } from '@queries/client';
import { saveEmailComposeDraft } from '@queries/email/graphql/compose';
import { unscheduleEmailMessage } from '@queries/email/integration';
import { emailKeys } from '@queries/email/keys';
import {
  cancelEmailSendAndConfirm,
  EmailSendCancellationPending,
  EmailSendCancellationTooLate,
  EmailSendDeliveryUnconfirmed,
  readEmailSendIntents,
} from '@queries/email/send-queue';
import { Telemetry } from '@rox-one/observability';
import type { EmailDraft } from './core/email-draft';
import { prepareEmailBodyFromHtml } from './primitives/prepare-email-body';
import { endUndoSend, tryBeginUndoSend } from './primitives/undo-send-claim';

/**
 * Guards undo-send against duplicate invocations. The undo toast stays
 * clickable during its dismiss animation, so a double-click fires undoSend
 * twice; the second unschedule 404s (the scheduled row is already gone) and
 * flashes a false "Failed to undo send".
 *
 * An id stays claimed after a successful undo so late clicks stay inert; a
 * failed undo releases it (retry allowed), and a new send of the same draft
 * releases it to open the next undo cycle.
 */
/**
 * Unschedule with one retry on transient failures (network errors, 5xx from a
 * redeploy or proxy blip). Retrying is safe: the endpoint treats an
 * already-undone send as success. 400 (already sent — the undo window passed)
 * and 404 (not found) are definitive and not retried.
 */
async function unscheduleWithRetry(
  draftId: string,
  linkId: string | undefined
) {
  const first = await unscheduleEmailMessage({ draftID: draftId }, linkId);
  if (first.isOk()) return first;
  const definitive = first.error.some(
    (e) =>
      e.code === 'NOT_FOUND' ||
      (e.code === 'HTTP_ERROR' && e.message.includes('status: 400'))
  );
  if (definitive) return first;
  await new Promise((resolve) => setTimeout(resolve, 500));
  return unscheduleEmailMessage({ draftID: draftId }, linkId);
}

/** Durable undo survives navigation and restores only confirmed cancellations. */
export async function runQueuedUndoSend(options: {
  draftId: string;
  attemptId: string;
  onUndone: () => Promise<void> | void;
}): Promise<void> {
  const { draftId, attemptId } = options;
  if (!tryBeginUndoSend(draftId)) return;
  try {
    const intent = (await readEmailSendIntents()).find(
      (row) => row.uuid === attemptId
    );
    if (!intent) throw new Error('This send is no longer available to undo');
    // A submitted send waits for the server to confirm the cancellation,
    // which online takes a moment; only then is the draft restored.
    await toast.promise(cancelEmailSendAndConfirm(intent), {
      loading: t('mailCompose.cancellingSend'),
    });
    await options.onUndone();
    toast.success(t('mailCompose.sendCancelled'));
  } catch (error) {
    endUndoSend(draftId);
    if (error instanceof EmailSendCancellationPending) {
      toast.alert(t('mailCompose.cancellationPending'), {
        subtext: t('mailCompose.waitingConfirmation'),
      });
      return;
    }
    Telemetry.error(
      error instanceof Error ? error : new Error(t('mailCompose.undoFailed'))
    );
    if (error instanceof EmailSendCancellationTooLate) {
      toast.failure(t('mailCompose.tooLate'), {
        subtext: t('mailCompose.deliveryStarted'),
      });
    } else {
      toast.failure(
        error instanceof EmailSendDeliveryUnconfirmed
          ? error.message
          : t('mailCompose.undoFailed')
      );
    }
  }
}

/** Unschedules legacy sends, then restores the composing surface with feedback. */
export async function runUndoSend(options: {
  draftId: string;
  /** The X-Email-Link-Id header value the send itself used. */
  linkId: string | undefined;
  onUndone: () => Promise<void> | void;
}): Promise<void> {
  const { draftId, linkId } = options;
  if (!tryBeginUndoSend(draftId)) return;
  try {
    const result = await unscheduleWithRetry(draftId, linkId);
    // A non-2xx response comes back as an Err Result (it doesn't throw), so
    // bail before reverting the send appearance in the UI.
    if (result.isErr()) {
      endUndoSend(draftId);
      Telemetry.error(
        new Error(
          `Failed to undo send for draft ${draftId}: ${result.error
            .map((e) => `${e.code}: ${e.message}`)
            .join(', ')}`
        )
      );
      // 400 is the backend's "already sent" — the undo window has passed.
      const alreadySent = result.error.some(
        (e) => e.code === 'HTTP_ERROR' && e.message.includes('status: 400')
      );
      if (alreadySent) {
        toast.failure(t('mailCompose.tooLate'), {
          subtext: t('mailCompose.emailAlreadySent'),
        });
      } else {
        toast.failure(t('mailCompose.undoFailed'));
      }
      return;
    }
    queryClient.invalidateQueries({
      queryKey: emailKeys.previews._def,
    });

    await options.onUndone();

    toast.success(t('mailCompose.sendCancelled'));
  } catch (e) {
    endUndoSend(draftId);
    Telemetry.error(
      e instanceof Error
        ? e
        : new Error(`Failed to undo send for draft ${draftId}`)
    );
    toast.failure(t('mailCompose.undoFailed'));
  }
}

/**
 * Overwrites the server-side draft with the pre-send content — the
 * unscheduled message still carries the sent body (appended reply chain /
 * watermark and injected signature baked in). A failure is non-fatal: the
 * composer restores from its snapshot either way, and the next draft
 * autosave overwrites the stale body.
 */
export async function restoreDraftBodyAfterUndo(
  draft: Omit<EmailDraft, 'body_html'>,
  bodyHtml: string,
  linkId: string | undefined
): Promise<void> {
  const prepared = prepareEmailBodyFromHtml(bodyHtml);
  try {
    await saveEmailComposeDraft({
      draft: { ...draft, body_html: prepared.bodyHtml },
      inboxId: linkId,
    });
  } catch (error) {
    Telemetry.error(
      error instanceof Error
        ? error
        : new Error('Failed to restore draft body after undo-send')
    );
  }
}
