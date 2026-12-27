import { type Span, Telemetry } from '@rox-one/observability';
import { type DocumentTurnHolder, TURN_LEASE_MS } from './turn-queue';

/** Longest wait for other sessions; the edit's caller gives up soon after. */
const TURN_WAIT_MS = 120_000;
const RENEW_EVERY_MS = 2_000;
/** Unrenewed for this long, the turn counts as lost. The lease itself runs out
 *  later, so nobody else writes before this session has stopped. */
const GIVE_UP_MS = TURN_LEASE_MS - 2 * RENEW_EVERY_MS;

type SessionTurnOptions = {
  turn: DocumentTurnHolder;
  documentId: string;
  /** Runs once the turn is held, before any write: read what others wrote. */
  begin: () => Promise<void>;
  /** Runs before the turn is passed on. Throws when the writes are not stored. */
  end: (span: Span) => Promise<void>;
  /** Drop the writes that are not stored: outside the turn they must not arrive. */
  abandon: () => void;
  /** The edit's caller went away. */
  signal?: AbortSignal;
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
  private held = false;
  private renewedAt = 0;
  private renewal?: ReturnType<typeof setInterval>;
  /** Another session waits for the turn: finish without typing pauses. */
  wanted = false;
  /** Why this session cannot write any more. Its later writes fail at once, and
   *  so must the session. */
  failure?: Error;

  constructor(private readonly opts: SessionTurnOptions) {}

  readonly run = async <T>(
    write: () => Promise<T>,
    span?: Span
  ): Promise<T> => {
    while (this.closing) await this.closing;
    if (this.failure) throw this.failure;
    this.writers++;
    try {
      this.opening ??= this.open(span);
      await this.opening;
      if (this.failure) throw this.failure;
      return await write();
    } finally {
      this.writers--;
      if (this.writers === 0) {
        this.closing = this.close(span);
        await this.closing;
        this.opening = undefined;
        this.closing = undefined;
      }
    }
  };

  private async open(parent?: Span): Promise<void> {
    const span = childSpan('edit.turn_wait', parent);
    span.setAttr('document.id', this.opts.documentId);
    try {
      await this.take();
      this.held = true;
      this.renewedAt = Date.now();
      this.renewal = setInterval(() => void this.renew(), RENEW_EVERY_MS);
      await this.opts.begin();
    } catch (e) {
      this.failure = toError(e);
      span.error(this.failure);
      throw this.failure;
    } finally {
      span.setAttr('turn.taken', this.held);
      span.end();
    }
  }

  private async take(): Promise<void> {
    const { signal, turn } = this.opts;
    const leave = () => void this.release();
    signal?.throwIfAborted();
    signal?.addEventListener('abort', leave, { once: true });
    try {
      const taken = await turn
        .take(this.holder, TURN_WAIT_MS)
        .catch(async () => {
          // The turn's object restarted and forgot its holder: let the holder's
          // renewal come first.
          await new Promise((resolve) =>
            setTimeout(resolve, 2 * RENEW_EVERY_MS)
          );
          signal?.throwIfAborted();
          return turn.take(this.holder, TURN_WAIT_MS);
        });
      signal?.throwIfAborted();
      if (!taken)
        throw new Error(
          'another edit is still being written to this document; try again once it is done'
        );
    } finally {
      signal?.removeEventListener('abort', leave);
    }
  }

  private async renew(): Promise<void> {
    // Checked here as well as on the answer, which may never come.
    if (this.expired()) return this.lose();
    const sentAt = Date.now();
    try {
      const { held, wanted } = await this.opts.turn.renew(this.holder);
      if (!this.held) return;
      // An answer this late may give back a turn others had in between.
      if (!held || this.expired()) return this.lose();
      this.renewedAt = Math.max(this.renewedAt, sentAt);
      this.wanted = wanted;
    } catch (e) {
      // The next renewal is well within the lease.
      console.error('failed to renew the turn at the document:', e);
    }
  }

  private expired(): boolean {
    return Date.now() - this.renewedAt >= GIVE_UP_MS;
  }

  private lose(): void {
    if (this.failure) return;
    this.failure = new Error('this edit lost its turn at the document');
    this.opts.abandon();
    Telemetry.warn('edit session lost its turn at the document', {
      'document.id': this.opts.documentId,
    });
  }

  /** Never throws: what the writers did stands, and `failure` ends the session. */
  private async close(parent?: Span): Promise<void> {
    if (this.held && !this.failure) {
      const span = childSpan('edit.turn_store', parent);
      span.setAttr('document.id', this.opts.documentId);
      try {
        await this.opts.end(span);
      } catch (e) {
        const failure = toError(e);
        this.failure ??= failure;
        this.opts.abandon();
        span.error(failure);
      } finally {
        span.end();
      }
    }
    clearInterval(this.renewal);
    this.held = false;
    this.wanted = false;
    await this.release();
  }

  private async release(): Promise<void> {
    try {
      await this.opts.turn.release(this.holder);
    } catch (e) {
      // An unreleased turn runs out by itself.
      console.error('failed to release the turn at the document:', e);
    }
  }
}

/** Coders start in stream callbacks, where the ambient span is unreliable. */
function childSpan(name: string, parent?: Span): Span {
  return parent ? parent.span(name) : Telemetry.span(name);
}

function toError(e: unknown): Error {
  return e instanceof Error ? e : new Error(String(e));
}
