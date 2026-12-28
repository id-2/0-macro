import { fireAndForget } from '@core/util/fireAndForget';
import { ResultAsync } from 'neverthrow';
import { createSignal, onCleanup } from 'solid-js';
import type { MacrodStatus } from './macrod';

const SURFACE = 'macrod-pairing-confirmation';

/** What the confirmation needs of the bundled daemon and the account. */
export type PairingConfirmationCapabilities = {
  status: () => Promise<MacrodStatus>;
  onStatus: (
    callback: (status: MacrodStatus) => void
  ) => Promise<() => void | Promise<void>>;
  stop: () => Promise<unknown>;
  /** The account the question names. */
  shownUserId: () => string | undefined;
  /** The account the server has signed in right now. */
  fetchUserId: () => Promise<string | undefined>;
  /** Approve the pairing for the signed-in account. */
  approve: (code: string) => Promise<unknown>;
  onApproveFailed: (error: unknown) => void;
};

/**
 * The bundled daemon's open pairing, waiting for the user's answer. Nothing
 * is approved without `connect`; `decline` stops the daemon, which would
 * otherwise keep opening new codes. The session can change in another window
 * while the question waits, so the approval first checks that the account is
 * still the one the user was shown.
 */
export function createPairingConfirmation(
  caps: PairingConfirmationCapabilities
) {
  const [code, setCode] = createSignal<string>();
  /** The code being approved, or approved and not yet collected. */
  const [answered, setAnswered] = createSignal<string>();

  const handleStatus = (status: MacrodStatus) =>
    setCode(
      status.phase === 'pairing' ? (status.pairingCode ?? undefined) : undefined
    );

  let disposed = false;
  let unlisten: (() => void | Promise<void>) | undefined;
  const stopListening = async () => {
    await unlisten?.();
  };
  const subscribe = async () => {
    unlisten = await caps.onStatus(handleStatus);
    if (disposed) return await stopListening();
    // A pairing opened before this started (e.g. before sign-in) only shows
    // up in the snapshot.
    handleStatus(await caps.status());
  };
  fireAndForget(subscribe(), SURFACE);
  onCleanup(() => {
    disposed = true;
    fireAndForget(stopListening(), SURFACE);
  });

  const approveAs = async (current: string, userId: string) => {
    if ((await caps.fetchUserId()) !== userId)
      throw new Error('The signed-in account changed');
    await caps.approve(current);
  };

  const connect = async () => {
    const current = code();
    const userId = caps.shownUserId();
    if (!current || !userId || answered() === current) return;
    setAnswered(current);
    const result = await ResultAsync.fromPromise(
      approveAs(current, userId),
      (error) => error
    );
    if (result.isOk()) return;
    // Still open, so the user can try again.
    setAnswered(undefined);
    caps.onApproveFailed(result.error);
  };

  const decline = async () => {
    setCode(undefined);
    await caps.stop();
  };

  const pending = () => code() !== undefined && answered() === code();

  return { code, pending, connect, decline };
}
