import type { EmailMessage } from '@app/features/email-message/core/email-message';
import { t } from '@app/lib/i18n';

import { getFirstName } from './name';

export function isViewerAddress(
  address: string | null | undefined,
  viewerEmail: string | undefined
): boolean {
  if (!address || !viewerEmail) return false;
  return address.toLowerCase() === viewerEmail.toLowerCase();
}

/**
 * Get the sender display name, showing "Me" for the current user
 */
export function getSenderDisplayName(
  message: EmailMessage,
  currentUserEmail?: string
): string {
  if (isViewerAddress(message.from?.email, currentUserEmail)) {
    return t('emailMessage.me');
  }
  const from = message.from;
  if (!from) return t('emailMessage.unknown');
  if (from.name) {
    return getFirstName(from.name);
  }
  return from.email ?? t('emailMessage.unknown');
}

/**
 * Convert the message sender email to a macro id for user tooling.
 */
export function getSenderMacroId(message: EmailMessage): string | undefined {
  const senderEmail = message.from?.email;
  return senderEmail?.includes('@') ? `macro|${senderEmail}` : undefined;
}

interface Recipient {
  name?: string | null;
  email?: string | null;
}

/**
 * Get recipient display name, showing "Me" for the current user
 */
export function getRecipientDisplayName(
  recipient: Recipient,
  currentUserEmail?: string
): string {
  if (isViewerAddress(recipient.email, currentUserEmail))
    return t('emailMessage.meRecipient');
  return recipient.name
    ? getFirstName(recipient.name)
    : (recipient.email?.split('@')[0] ?? '');
}
