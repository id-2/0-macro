/** How long a turn lasts unless it is renewed, so a lost holder frees it. */
export const TURN_LEASE_MS = 15_000;

/** The document's turn, as an edit session sees it. */
export type DocumentTurnHolder = {
  /** Wait for the turn; false when it did not come free within `waitMs`. */
  take(holder: string, waitMs: number): Promise<boolean>;
  /** Keep the turn. `wanted`: another session is waiting for it. */
  renew(holder: string): Promise<{ held: boolean; wanted: boolean }>;
  /** Give the turn up, or stop waiting for it. */
  release(holder: string): Promise<void>;
};

type Waiter = { holder: string; settle: (taken: boolean) => void };

/** Hands one turn to its takers in the order they asked. */
export class TurnQueue {
  private current?: { holder: string; until: number };
  private readonly waiting: Waiter[] = [];
  private expiry?: ReturnType<typeof setTimeout>;

  take(holder: string, waitMs: number): Promise<boolean> {
    this.next();
    if (!this.current) {
      this.hold(holder);
      return Promise.resolve(true);
    }
    return new Promise((resolve) => {
      const waiter: Waiter = {
        holder,
        settle: (taken) => {
          clearTimeout(timeout);
          resolve(taken);
        },
      };
      const timeout = setTimeout(() => this.leave(waiter), waitMs);
      this.waiting.push(waiter);
      this.watch();
    });
  }

  renew(holder: string): { held: boolean; wanted: boolean } {
    this.next();
    if (this.current && this.current.holder !== holder)
      return { held: false, wanted: false };
    this.hold(holder);
    return { held: true, wanted: this.waiting.length > 0 };
  }

  release(holder: string): void {
    const waiter = this.waiting.find((each) => each.holder === holder);
    if (waiter) this.leave(waiter);
    if (this.current?.holder !== holder) return;
    this.current = undefined;
    this.next();
  }

  private leave(waiter: Waiter): void {
    this.waiting.splice(this.waiting.indexOf(waiter), 1);
    waiter.settle(false);
  }

  private hold(holder: string): void {
    this.current = { holder, until: Date.now() + TURN_LEASE_MS };
  }

  /** Pass the turn on when nobody holds it any more. */
  private next(): void {
    if (this.current && this.current.until > Date.now()) return;
    this.current = undefined;
    const waiter = this.waiting.shift();
    if (!waiter) return;
    this.hold(waiter.holder);
    waiter.settle(true);
    if (this.waiting.length > 0) this.watch();
  }

  /** While someone waits, notice a holder that stopped renewing. */
  private watch(): void {
    if (this.expiry !== undefined || !this.current) return;
    this.expiry = setTimeout(() => {
      this.expiry = undefined;
      this.next();
      if (this.waiting.length > 0) this.watch();
    }, this.current.until - Date.now());
  }
}
