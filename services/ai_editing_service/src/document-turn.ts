import { DurableObject } from 'cloudflare:workers';
import { type DocumentTurnHolder, TurnQueue } from './turn-queue';

/** One per document: lets the edit sessions on it write one after another. */
export class DocumentTurn extends DurableObject implements DocumentTurnHolder {
  // Memory is enough. After a restart the holder's next renewal takes the free
  // turn again.
  private readonly queue = new TurnQueue();

  async take(holder: string, waitMs: number): Promise<boolean> {
    return this.queue.take(holder, waitMs);
  }

  async renew(holder: string): Promise<{ held: boolean; wanted: boolean }> {
    return this.queue.renew(holder);
  }

  async release(holder: string): Promise<void> {
    this.queue.release(holder);
  }
}
