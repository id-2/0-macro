import { Telemetry } from '@rox-one/observability';
import type { DocumentTurnHolder } from './turn-queue';

/** Longest wait for other sessions; the edit's caller gives up soon after. */
const TURN_WAIT_MS = 120_000;
const RENEW_EVERY_MS = 2_000;

type SessionTurnOptions = {
  turn: DocumentTurnHolder;
  /** Runs once the turn is held, before any write: read what others wrote. */
  begin: () => Promise<void>;
  /** Runs before the turn is passed on: the writes must be stored by then. */
  end: () => Promise<void>;
};

/**
 * One edit session's turn at writing to its document.
 *
 * Two sessions that change the same text before either has seen the other's
 * change both succeed, and the merge interleaves their characters. So a
 * session writes only while it holds the document's turn. It holds it for a
 * `runCode` call, never while a model thinks, and its own writers share it.
 */
export class SessionTurn {
  private readonly holder = crypto.randomUUID();
  private writers = 0;
  private opening?: Promise<void>;
  private closing?: Promise<void>;
  private renewal?: ReturnType<typeof setInterval>;
  /** Another session waits for the turn: finish without typing pauses. */
  wanted = false;
  /** Why this session could not get a turn. Its later writes fail at once. */
  failure?: Error;

  constructor(private readonly opts: SessionTurnOptions) {}

  readonly run = async <T>(write: () => Promise<T>): Promise<T> => {
    while (this.closing) await this.closing;
    if (this.failure) throw this.failure;
    this.writers++;
    try {
      this.opening ??= this.open();
      await this.opening;
      return await write();
    } finally {
      this.writers--;
      if (this.writers === 0) {
        this.closing = this.close().finally(() => {
          this.opening = undefined;
          this.closing = undefined;
        });
        await this.closing;
      }
    }
  };

  private async open(): Promise<void> {
    await Telemetry.span('edit.turn_wait', async (span) => {
      try {
        const taken = await this.opts.turn.take(this.holder, TURN_WAIT_MS);
        span.setAttr('turn.taken', taken);
        if (!taken)
          throw new Error(
            'another edit is still being written to this document; try again once it is done'
          );
        this.renewal = setInterval(() => void this.renew(), RENEW_EVERY_MS);
        await this.opts.begin();
      } catch (e) {
        this.failure = e instanceof Error ? e : new Error(String(e));
        span.error(this.failure);
        throw this.failure;
      }
    });
  }

  private async renew(): Promise<void> {
    try {
      const { held, wanted } = await this.opts.turn.renew(this.holder);
      this.wanted = wanted;
      if (!held) console.error('edit session lost its turn at the document');
    } catch (e) {
      // The next renewal is well within the lease.
      console.error('failed to renew the turn at the document:', e);
    }
  }

  private async close(): Promise<void> {
    try {
      if (!this.failure) await this.opts.end();
    } finally {
      clearInterval(this.renewal);
      this.wanted = false;
      // An unreleased turn runs out by itself.
      await this.opts.turn.release(this.holder).catch((e) => {
        console.error('failed to release the turn at the document:', e);
      });
    }
  }
}
