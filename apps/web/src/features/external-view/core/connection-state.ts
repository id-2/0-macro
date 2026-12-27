import {
  accountStatus,
  type WhatsAppAccount,
} from '../../whatsapp-linked/core/account';

/**
 * What the sidebar can say about the viewer's own account. `unknown` is a read
 * that failed, never shown as not connected.
 */
export type ConnectionState =
  | 'checking'
  | 'unknown'
  | 'not-connected'
  | 'signed-out'
  | 'connected';

export function connectionState(read: {
  isPending: boolean;
  /** `null` when no account was ever linked, `undefined` until one is read. */
  account: WhatsAppAccount | null | undefined;
}): ConnectionState {
  if (read.account === undefined)
    return read.isPending ? 'checking' : 'unknown';
  const status = accountStatus(read.account);
  if (status.kind === 'connected') return 'connected';
  return status.reconnect ? 'signed-out' : 'not-connected';
}
