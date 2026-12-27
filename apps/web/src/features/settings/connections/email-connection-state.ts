import type { Link as EmailLink } from '@service-email/generated/schemas/link';
import { SyncStatus } from '@service-email/generated/schemas/syncStatus';

type InboxHealth = Pick<EmailLink, 'needs_reauth' | 'removing' | 'sync_status'>;

/** What a provider's inboxes amount to, as one row of the list says it. */
export type EmailConnectionState =
  /** The inboxes are being read. */
  | 'checking'
  /** The inboxes could not be read, so nothing is known about them. */
  | 'unknown'
  | 'not-connected'
  | 'reconnect'
  | 'mailbox-unavailable'
  | 'sync-error'
  | 'syncing'
  | 'sync-off'
  | 'connected'
  /** Only inboxes whose data is being removed are left. */
  | 'removing';

/**
 * The state that needs the user most, over all of a provider's inboxes. An
 * inbox being removed is not a connection: it counts only when no other is
 * left, and never as syncing.
 */
export function emailConnectionState(inboxes: {
  pending: boolean;
  failed: boolean;
  links: readonly InboxHealth[];
}): EmailConnectionState {
  if (inboxes.failed) return 'unknown';
  if (inboxes.pending) return 'checking';
  const active = inboxes.links.filter((link) => !link.removing);
  if (active.length === 0)
    return inboxes.links.length > 0 ? 'removing' : 'not-connected';
  const some = (status: SyncStatus) =>
    active.some((link) => link.sync_status === status);
  if (active.some((link) => link.needs_reauth) || some(SyncStatus.NEEDS_REAUTH))
    return 'reconnect';
  if (some(SyncStatus.MAILBOX_UNAVAILABLE)) return 'mailbox-unavailable';
  if (some(SyncStatus.ERROR)) return 'sync-error';
  if (some(SyncStatus.SYNCING)) return 'syncing';
  if (some(SyncStatus.INACTIVE)) return 'sync-off';
  return 'connected';
}
