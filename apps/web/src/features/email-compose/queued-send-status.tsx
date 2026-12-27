import { t } from '@app/lib/i18n';
import { deviceLooksOffline } from '@core/util/connectivity';
import { fireAndForget } from '@core/util/fireAndForget';
import { cancelServerEmailSend } from '@queries/email/cancel-server-send';
import { departedSendHeld } from '@queries/email/departed-sends';
import { useQueuedEmailSends } from '@queries/email/queued-sends';
import { emailSendStorageWarning } from '@queries/email/send-intent';
import {
  cancelEmailSendQueued,
  type EmailSendIntent,
  emailSendLocked,
  recoverEmailSendIntent,
  restoreCancelledEmailSend,
  settledSendAttempt,
} from '@queries/email/send-queue';
import {
  hasMoreServerEmailSends,
  loadMoreServerEmailSends,
  refreshServerEmailSends,
  type ServerEmailSend,
  serverEmailSends,
  serverEmailSendsError,
} from '@queries/email/server-sends';
import { Button } from '@ui';
import { createEffect, createSignal, For, on, Show } from 'solid-js';
import { match } from 'ts-pattern';

/**
 * Routine delivery is silent. A send shows here only while it waits on this
 * device, needs the user, or is scheduled for later.
 */
function sendNeedsNotice(intent: EmailSendIntent, offline: boolean) {
  const status = settledSendAttempt(intent)?.status;
  if (status === 'SENT') return false;
  if (
    intent.metadata.payload.input.message.sendTime ||
    !emailSendLocked(intent) ||
    intent.dispatch?.paused ||
    intent.phase === 'failed' ||
    status === 'FAILED' ||
    status === 'DELIVERY_UNCONFIRMED'
  )
    return true;
  // Delivery and Undo in progress stay silent unless they are stuck.
  if (
    !intent.cancellationRequested &&
    (status === 'ACCEPTED' ||
      status === 'SENDING' ||
      intent.phase === 'committed')
  )
    return false;
  return offline || (intent.dispatch?.failures ?? 0) > 0;
}

/** A failed send's message says what stopped its draft. */
type FailedSendMessage =
  | { operationStatus: { issue: string | null } | null }
  | null
  | undefined;

function sendFailure(message: FailedSendMessage) {
  const reason = match(message?.operationStatus?.issue)
    .with('DRAFT_CONFLICT', () => t('mailCompose.mailboxChanged'))
    .with('SEND_REJECTED', () => t('mailCompose.providerRejected'))
    .with('ACCESS_REVOKED', () => t('mailCompose.accessChanged'))
    .with('INVALID_CONTENT', () => t('mailCompose.providerSaveFailed'))
    .otherwise(() => t('mailCompose.cancelToRecover'));
  return t('mailCompose.sendFailedReason', { reason });
}

/** App-facing persistent send status, shared by Drafts and conversation hosts. */
export function QueuedSendStatus(props: {
  threadId?: string;
  inboxIds?: readonly string[];
}) {
  const sends = useQueuedEmailSends();
  const visible = () =>
    sends.intents().filter((intent) => {
      const { draft, input } = intent.metadata.payload;
      const attempt = settledSendAttempt(intent);
      return (
        sendNeedsNotice(intent, deviceLooksOffline()) &&
        (!props.threadId ||
          intent.resolvedThreadId === props.threadId ||
          draft.threadDbId === props.threadId ||
          attempt?.threadId === props.threadId) &&
        (!props.inboxIds?.length ||
          props.inboxIds.includes(String(input.attempt.linkId)))
      );
    });
  const visibleServer = () =>
    serverEmailSends().filter(
      (row) =>
        !sends
          .intents()
          .some(
            (local) =>
              local.uuid === row.attempt.attemptId &&
              local.metadata.payload.input.attempt.linkId === row.linkId
          ) &&
        !departedSendHeld(row.attempt.attemptId) &&
        (row.attempt.status === 'FAILED' ||
          row.attempt.status === 'DELIVERY_UNCONFIRMED' ||
          (row.attempt.status === 'ACCEPTED' && !!row.attempt.sendTime)) &&
        (!props.threadId || row.attempt.threadId === props.threadId) &&
        (!props.inboxIds?.length || props.inboxIds.includes(row.linkId))
    );
  // The last server poll can still list a send this device just retired.
  createEffect(
    on(
      () => sends.intents().map((intent) => intent.uuid),
      (ids, previous) => {
        if (previous?.some((id) => !ids.includes(id)))
          fireAndForget(refreshServerEmailSends(), 'email-server-sends');
      }
    )
  );
  return (
    <Show
      when={
        visible().length > 0 ||
        visibleServer().length > 0 ||
        emailSendStorageWarning()
      }
    >
      {/* Full-frame phone views leave the top inset to their content. This
          panel sits above that content, so it takes the inset in its place.
          The sibling rule names `html` outright: `touch:[&~*]` puts a complex
          selector inside `:where()`, which Chrome treats as a universal
          sibling rule, so every element inserted anywhere in the app would
          restyle its parent's whole subtree. */}
      <div
        class="shrink-0 border-b border-edge-muted p-3 touch:pt-[calc(var(--mobile-content-inset-top,0px)+0.75rem)] [html[data-touch-device=true]_&~*]:[--mobile-content-inset-top:0px]"
        aria-label={t('mailCompose.queuedSends')}
      >
        <For each={visible()}>
          {(intent) => (
            <SendStatus intent={intent} refresh={() => sends.refresh()} />
          )}
        </For>
        <Show when={emailSendStorageWarning()}>
          <p class="text-xs text-ink-muted" role="alert">
            {emailSendStorageWarning()}
          </p>
        </Show>
        <For each={visibleServer()}>
          {(row) => <ServerSendStatus row={row} />}
        </For>
        <Show when={visibleServer().length > 0 && serverEmailSendsError()}>
          <p class="text-xs text-ink-muted" role="status">
            {serverEmailSendsError()}
          </p>
        </Show>
        <Show when={hasMoreServerEmailSends()}>
          <Button
            variant="secondary"
            onClick={() =>
              fireAndForget(loadMoreServerEmailSends(), 'email-more-sends')
            }
          >
            {t('mailCompose.loadMoreSends')}
          </Button>
        </Show>
      </div>
    </Show>
  );
}

function ServerSendStatus(props: { row: ServerEmailSend }) {
  const [working, setWorking] = createSignal(false);
  const [error, setError] = createSignal<string>();
  const status = () => props.row.attempt.status;
  const cancellable = () => status() === 'ACCEPTED' || status() === 'FAILED';
  const action = async () => {
    setWorking(true);
    setError(undefined);
    try {
      if (cancellable()) await cancelServerEmailSend(props.row);
      else await refreshServerEmailSends();
    } catch (error) {
      setError(
        error instanceof Error
          ? error.message
          : t('mailCompose.statusUpdateFailed')
      );
    } finally {
      setWorking(false);
    }
  };
  return (
    <div class="flex items-start justify-between gap-3 py-1">
      <div class="min-w-0">
        <div class="truncate text-sm text-ink">
          {props.row.attempt.message?.subject || '(No subject)'}
        </div>
        <div class="text-xs text-ink-muted" role="status">
          {status() === 'ACCEPTED'
            ? t('mailCompose.scheduled')
            : status() === 'FAILED'
              ? sendFailure(props.row.attempt.message)
              : status() === 'DELIVERY_UNCONFIRMED'
                ? t('mailCompose.unconfirmedCheckSent')
                : t('mailCompose.sending')}
          <Show when={props.row.attempt.sendTime}>
            {' · '}
            {new Date(props.row.attempt.sendTime!).toLocaleString()}
          </Show>
        </div>
        <Show when={error()}>
          <p class="text-xs text-ink" role="alert">
            {error()}
          </p>
        </Show>
      </div>
      <Button
        variant="ghost"
        disabled={working()}
        onClick={() => fireAndForget(action(), 'email-server-send')}
      >
        {cancellable()
          ? t('mailCompose.cancelAndRestore')
          : t('mailCompose.checkStatus')}
      </Button>
    </div>
  );
}

function SendStatus(props: {
  intent: EmailSendIntent;
  refresh: () => Promise<void>;
}) {
  const [working, setWorking] = createSignal(false);
  const [error, setError] = createSignal<string>();
  const status = () => settledSendAttempt(props.intent)?.status;
  const label = () => {
    if (!emailSendLocked(props.intent)) return t('mailCompose.sendCancelled');
    if (status() === 'DELIVERY_UNCONFIRMED')
      return t('mailCompose.unconfirmedLong');
    if (status() === 'FAILED')
      return sendFailure(settledSendAttempt(props.intent)?.message);
    if (props.intent.dispatch?.paused) return props.intent.dispatch.error;
    if (props.intent.phase === 'failed') return t('mailCompose.needsAttention');
    if (emailSendLocked(props.intent) && props.intent.cancellationRequested)
      return t('mailCompose.cancellationPending');
    if (status() === 'ACCEPTED') return t('mailCompose.scheduled');
    if (status() === 'SENDING' || props.intent.phase === 'committed')
      return t('mailCompose.sending');
    // A retried attempt says what it is waiting for (a connection, or the
    // server's answer).
    if (props.intent.dispatch?.failures && props.intent.dispatch.error)
      return props.intent.dispatch.error;
    return props.intent.submissionStarted
      ? t('mailCompose.checkingServer')
      : t('mailCompose.queuedOnDevice');
  };
  const cancel = async () => {
    setWorking(true);
    setError(undefined);
    try {
      if (emailSendLocked(props.intent))
        await cancelEmailSendQueued(props.intent);
      else await restoreCancelledEmailSend(props.intent);
      await props.refresh();
    } catch (error) {
      setError(
        error instanceof Error ? error.message : t('mailCompose.cancelFailed')
      );
    } finally {
      setWorking(false);
    }
  };
  const checkStatus = async () => {
    setWorking(true);
    setError(undefined);
    try {
      await recoverEmailSendIntent(props.intent);
      await props.refresh();
    } catch (error) {
      setError(
        error instanceof Error ? error.message : t('mailCompose.statusFailed')
      );
    } finally {
      setWorking(false);
    }
  };
  return (
    <div class="flex items-start justify-between gap-3 py-1">
      <div class="min-w-0">
        <div class="truncate text-sm text-ink">
          {props.intent.metadata.payload.draft.subject || '(No subject)'}
        </div>
        <div class="text-xs text-ink-muted" role="status">
          {label()}
          <Show when={props.intent.metadata.payload.input.message.sendTime}>
            {(sendTime) => <> · {new Date(sendTime()).toLocaleString()}</>}
          </Show>
        </div>
        <Show when={error()}>
          <div class="text-xs text-ink" role="alert">
            {error()}
          </div>
        </Show>
        <Show when={props.intent.phase === 'failed'}>
          <details class="text-xs text-ink-muted">
            <summary>{t('mailCompose.viewSaved')}</summary>
            <div>
              {props.intent.metadata.payload.input.message.to
                ?.map((contact) => contact.email)
                .join(', ')}
            </div>
            <pre class="whitespace-pre-wrap">
              {props.intent.metadata.payload.input.restoreBodyText ??
                props.intent.metadata.payload.input.message.bodyText}
            </pre>
          </details>
        </Show>
      </div>
      <Show
        when={status() !== 'SENDING' && status() !== 'DELIVERY_UNCONFIRMED'}
      >
        <Button
          variant="ghost"
          disabled={
            working() ||
            (emailSendLocked(props.intent) &&
              props.intent.cancellationRequested)
          }
          onClick={() => fireAndForget(cancel(), 'email-compose-cancel-send')}
        >
          {emailSendLocked(props.intent)
            ? t('mailCompose.cancel')
            : t('mailCompose.restoreDraft')}
        </Button>
      </Show>
      <Show
        when={
          status() === 'DELIVERY_UNCONFIRMED' || props.intent.dispatch?.paused
        }
      >
        <Button
          variant="ghost"
          disabled={working()}
          onClick={() =>
            fireAndForget(checkStatus(), 'email-compose-check-send')
          }
        >
          {t('mailCompose.checkStatus')}
        </Button>
      </Show>
    </div>
  );
}
