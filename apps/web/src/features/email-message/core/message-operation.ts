import { t } from '@app/lib/i18n';
import type {
  ApiSendRejectionReason,
  SubmissionRefusal,
} from '@service-email/generated/schemas';
import { match } from 'ts-pattern';

/** Opaque versions of a provider-independent mailbox write. */
export interface MessageOperation {
  state:
    | 'PENDING'
    | 'SYNCHRONIZED'
    | 'CONFLICT'
    | 'UNCERTAIN'
    | 'SUBMITTING'
    | 'CONFIRMING'
    | 'SENT'
    | 'DELETED'
    | 'CANCELLED'
    | 'FAILED';
  revision: string;
  remoteVersion?: string | null;
  sendRejectionReason?: ApiSendRejectionReason | null;
  sendRefusal?: SubmissionRefusal | null;
  issue?:
    | 'ACCEPTING_REMOTE'
    | 'DRAFT_CONFLICT'
    | 'CREATION_UNKNOWN'
    | 'ATTACHMENT_UNKNOWN'
    | 'SEND_UNKNOWN'
    | 'SEND_REJECTED'
    | 'ACCESS_REVOKED'
    | 'INVALID_CONTENT'
    | 'MOVE_PENDING'
    | 'MOVE_CONFLICT'
    | 'MOVE_SOURCE_SENT'
    | 'MOVE_REAUTHORIZATION'
    | 'MOVE_ORIGINAL_REMAINS'
    | null;
}

export type MessageResolutionAction =
  | 'keep_local'
  | 'use_provider'
  | 'recheck'
  | 'retry_send'
  | 'keep_original';

/** Keep delivery and autosave paused while a provider outcome needs a decision. */
export function operationBlocksEditing(
  operation?: MessageOperation | null
): boolean {
  if (!operation || operation.issue?.startsWith('MOVE_')) return false;
  // Invalid draft content is safe to correct: no submission was attempted.
  if (operation.state === 'FAILED' && operation.issue === 'INVALID_CONTENT')
    return false;
  return (
    operation.issue === 'ACCEPTING_REMOTE' ||
    !['PENDING', 'SYNCHRONIZED'].includes(operation.state)
  );
}

/**
 * A draft write awaiting a decision can still be discarded: the server deletes
 * a conflicted or unconfirmed draft. Delivery that started, or lost access,
 * cannot.
 */
export function operationBlocksDiscard(
  operation?: MessageOperation | null
): boolean {
  if (!operation || !operationBlocksEditing(operation)) return false;
  if (operation.state === 'CONFLICT') return false;
  return !(
    operation.state === 'UNCERTAIN' && operation.issue !== 'SEND_UNKNOWN'
  );
}

/** Moving a draft is how rejected content recovers, but not mid-move. */
export function operationBlocksInboxSwitch(
  operation?: MessageOperation | null
): boolean {
  return (
    operationBlocksEditing(operation) || !!operation?.issue?.startsWith('MOVE_')
  );
}

export function operationActions(
  operation: MessageOperation
): MessageResolutionAction[] {
  if (operation.issue?.startsWith('MOVE_'))
    return operation.issue === 'MOVE_PENDING' ||
      operation.issue === 'MOVE_ORIGINAL_REMAINS'
      ? ['keep_original']
      : ['recheck', 'keep_original'];
  if (
    operation.state === 'CONFLICT' &&
    operation.issue === 'DRAFT_CONFLICT' &&
    operation.remoteVersion
  ) {
    return ['keep_local', 'use_provider'];
  }
  if (operation.state === 'UNCERTAIN') {
    return operation.issue === 'SEND_UNKNOWN'
      ? ['recheck', 'retry_send']
      : ['recheck'];
  }
  if (operation.state === 'FAILED' && operation.issue === 'SEND_REJECTED')
    return ['retry_send'];
  return [];
}

/** Routine progress and confirmed outcomes stay silent, matching Gmail. */
const notSubmitted = () => t('emailMessage.notSubmitted');

export function operationDescription(
  operation: MessageOperation,
  recipientEmails?: readonly string[]
): string | undefined {
  if (operation.issue === 'MOVE_PENDING') return t('emailMessage.movePending');
  if (operation.issue === 'MOVE_CONFLICT')
    return t('emailMessage.moveConflict');
  if (operation.issue === 'MOVE_SOURCE_SENT')
    return t('emailMessage.moveSourceSent');
  if (operation.issue === 'MOVE_REAUTHORIZATION')
    return t('emailMessage.moveReauthorization');
  if (operation.issue === 'MOVE_ORIGINAL_REMAINS')
    return t('emailMessage.moveOriginalRemains');
  if (operation.issue === 'ACCEPTING_REMOTE')
    return t('emailMessage.acceptingRemote');
  if (operation.issue === 'SEND_REJECTED') {
    const detail = operation.sendRefusal;
    const description = match(detail?.phase)
      .with('sender', () => t('emailMessage.senderRefused'))
      .with('recipient', () => {
        const recipient =
          detail?.recipient_index == null
            ? undefined
            : recipientEmails?.[detail.recipient_index];
        return recipient
          ? t('emailMessage.recipientRefusedNamed', { recipient })
          : t('emailMessage.recipientRefused');
      })
      .with('message', () => t('emailMessage.messageRefused'))
      .with(undefined, () => undefined)
      .exhaustive(() => undefined);
    if (description) return description;
    return match(operation.sendRejectionReason)
      .with('CONNECTION_UNAVAILABLE', () => t('emailMessage.connectionFailed'))
      .with('PROVIDER_REJECTED', () => t('emailMessage.providerRefused'))
      .with(null, undefined, () => notSubmitted())
      .exhaustive(() => notSubmitted());
  }
  if (operation.issue === 'ACCESS_REVOKED')
    return t('emailMessage.accessRevoked');
  if (operation.issue === 'INVALID_CONTENT')
    return t('emailMessage.invalidContent');
  const descriptions: Record<MessageOperation['state'], string | undefined> = {
    PENDING: undefined,
    SYNCHRONIZED: undefined,
    CONFLICT: t('emailMessage.draftConflict'),
    UNCERTAIN:
      operation.issue === 'SEND_UNKNOWN'
        ? t('emailMessage.sendUnknown')
        : t('emailMessage.writeUnknown'),
    SUBMITTING: undefined,
    CONFIRMING: undefined,
    SENT: undefined,
    DELETED: undefined,
    CANCELLED: t('emailMessage.operationCancelled'),
    FAILED: t('emailMessage.operationAttention'),
  };
  return descriptions[operation.state];
}

/** Provider delivery still in flight; composers present it like their own send. */
export function operationSending(operation?: MessageOperation | null): boolean {
  return operation?.state === 'SUBMITTING' || operation?.state === 'CONFIRMING';
}

/** Sent and deleted are final and silent, so nothing needs to observe them. */
export function operationSettled(operation: MessageOperation): boolean {
  return operation.state === 'SENT' || operation.state === 'DELETED';
}

/** Moves and provider-rejected content stay editable but cannot deliver until resolved. */
export function operationBlocksSending(
  operation?: MessageOperation | null
): boolean {
  return (
    operationBlocksEditing(operation) ||
    !!operation?.issue?.startsWith('MOVE_') ||
    operation?.issue === 'INVALID_CONTENT'
  );
}
