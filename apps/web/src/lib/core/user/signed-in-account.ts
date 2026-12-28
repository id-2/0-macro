import { useEmail, useUserId } from '@core/context/user';
import { getDisplayName, getShownEmailFor } from './displayName';
import { tryRoxId } from './roxId';

/**
 * How to name the signed-in account in a question about it: its address, or
 * its name when it was made without a mailbox and has none to show.
 */
export function useSignedInAccountLabel() {
  const userId = useUserId();
  const email = useEmail();
  return () =>
    getShownEmailFor(userId(), email()) ??
    getDisplayName(tryRoxId(userId() ?? ''));
}
