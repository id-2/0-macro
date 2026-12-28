import type { QueryAccount } from '@queries/auth/account-scope';
import { createMemo, onCleanup } from 'solid-js';

type DmActions = {
  account(): QueryAccount | undefined;
  isCurrent(account: QueryAccount): boolean;
  view?: () => unknown;
  request(recipient: string): Promise<{ channel_id: string }>;
  show(channelId: string): void;
  failed(botId: string): void;
};

/** Only the initiating view and sign-in may act on the most recent reply. */
export function createDmOpener(actions: DmActions) {
  // A new identity even after going Back and reopening the same card.
  const source = createMemo(() => ({ view: actions.view?.() }));
  let latest = 0;
  onCleanup(() => latest++);

  return async (botId: string, onReady?: () => void) => {
    const request = ++latest;
    const account = actions.account();
    if (!account) return;
    const origin = source();
    const current = () =>
      request === latest && origin === source() && actions.isCurrent(account);
    let dm: { channel_id: string };
    try {
      dm = await actions.request(`bot|${botId}`);
    } catch {
      if (current()) actions.failed(botId);
      return;
    }
    if (!current()) return;
    onReady?.();
    actions.show(dm.channel_id);
  };
}
