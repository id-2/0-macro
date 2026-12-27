import type { BotMemoryEntry } from '../../../generated/cognition/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { AgentSession } from '../agent-sessions/agent-session';

/**
 * One thing a personal bot noted for itself. Its owner's other bots do not see it.
 *
 * @mcp-exclude Built from a listing record; no id-only reference an MCP call can pass.
 */
export class MemoryEntry {
  constructor(
    private readonly client: RoxClient,
    private readonly record: BotMemoryEntry,
  ) {}

  /** The entry's id. */
  get id(): string {
    return this.record.id;
  }

  /** One line of text. */
  get content(): string {
    return this.record.content;
  }

  /** The conversation whose turn wrote it, when known. */
  get source(): AgentSession | undefined {
    const session = this.record.sourceSessionId;
    return session ? AgentSession.byId(this.client, session) : undefined;
  }

  /** When the bot first saved it. */
  get createdAt(): string {
    return this.record.createdAt;
  }

  /** When the bot or its owner last changed it. */
  get updatedAt(): string {
    return this.record.updatedAt;
  }

  /**
   * Replace the text with one nonempty line. An agent may change only its own
   * entries; private or sensitive text is rejected with 422.
   *
   * @write
   * @idempotent
   */
  async edit(content: string): Promise<MemoryEntry> {
    return new MemoryEntry(
      this.client,
      unwrap(
        await this.client.cognition.updateMemoryEntry({
          path: { id: this.id },
          body: { content },
        }),
      ),
    );
  }

  /**
   * Delete the entry for good. An agent may delete only its own entries.
   *
   * @destructive
   * @idempotent
   */
  async delete(): Promise<void> {
    unwrap(
      await this.client.cognition.deleteMemoryEntry({
        path: { id: this.id },
      }),
    );
  }

  /** Serialize without the authenticated client. */
  toJSON() {
    return this.record;
  }
}

/**
 * The entries of `bot`, or of the calling agent; `undefined` when the calling
 * agent has no memory of its own.
 */
export async function readMemoryEntries(
  client: RoxClient,
  bot?: { id: string },
): Promise<MemoryEntry[] | undefined> {
  const { bot: entries } = unwrap(
    await client.cognition.listMemoryEntries({ query: { botId: bot?.id } }),
  );
  return entries?.map((entry) => new MemoryEntry(client, entry));
}
