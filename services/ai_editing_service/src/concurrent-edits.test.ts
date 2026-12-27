import type { LanguageModelV3Usage } from '@ai-sdk/provider';
import { LoroManager } from '@rox-one/collaboration/collab/manager';
import {
  createNoopLiveSyncSource,
  type SyncSourceEvent,
} from '@rox-one/collaboration/collab/source';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { markdownToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import { MockLanguageModelV3 } from 'ai/test';
import type { SerializedEditorState } from 'lexical';
import { LoroDoc, type VersionVector } from 'loro-crdt';
import { okAsync } from 'neverthrow';
import { describe, expect, it } from 'vitest';
import { createEditingSession, loadSnapshot } from './ai-editing/ai-toolkit';
import type { DocumentOp } from './ai-editing/editor';
import { serializeWithXml } from './ai-editing/utils';
import { runEditSession } from './run-edit';
import { type DocumentTurnHolder, TurnQueue } from './turn-queue';

const DOC = 'doc-1';
const TEXT = 'We ship the beta in Q3 with ten customers.';

const usage: LanguageModelV3Usage = {
  inputTokens: {
    total: 1,
    noCache: undefined,
    cacheRead: undefined,
    cacheWrite: undefined,
  },
  outputTokens: { total: 1, text: 1, reasoning: undefined },
};

/** A sync service that several sessions join. An update reaches the others
 *  only after `delayMs`, as it does over a network. */
function syncService(
  snapshot: Uint8Array,
  delayMs: number,
  /** How many pushes are lost: neither stored nor acknowledged. */
  lost = 0
) {
  const server = new LoroDoc();
  server.import(snapshot);
  const listeners = new Map<number, (event: SyncSourceEvent) => void>();
  let joined = 0;
  const join = () => {
    const id = joined++;
    return {
      ...createNoopLiveSyncSource(DOC),
      doInitialSync: () =>
        okAsync({
          snapshot: server.export({ mode: 'snapshot' }),
          awareness: new Uint8Array(),
        }),
      listen: (listener: (event: SyncSourceEvent) => void) => {
        listeners.set(id, listener);
        return () => listeners.delete(id);
      },
      requestUpdatesSince: (since: VersionVector) =>
        okAsync(server.export({ mode: 'update', from: since })),
      requestSnapshot: () => okAsync(server.export({ mode: 'snapshot' })),
      pushUpdate: async (updates: Uint8Array[]) => {
        if (lost > 0) {
          lost--;
          return false;
        }
        for (const update of updates) {
          server.import(update);
          setTimeout(() => {
            for (const [other, listener] of listeners)
              if (other !== id) listener({ type: 'update', update });
          }, delayMs);
        }
        return true;
      },
    };
  };
  return { server, join };
}

function documentTurn(): DocumentTurnHolder {
  const queue = new TurnQueue();
  return {
    take: (holder, waitMs) => queue.take(holder, waitMs),
    renew: async (holder) => queue.renew(holder),
    release: async (holder) => queue.release(holder),
  };
}

async function toXml(snapshot: Uint8Array): Promise<string> {
  const manager = new LoroManager(MARKDOWN_LORO_SCHEMA, { documentId: DOC });
  (await manager.initializeFromSnapshot(snapshot))._unsafeUnwrap();
  const session = createEditingSession();
  loadSnapshot(
    session,
    manager.mirror!.getState() as unknown as SerializedEditorState
  );
  manager.dispose();
  return serializeWithXml(session);
}

type Agent = {
  /** What it writes on each `runCode` call; the last entry repeats. */
  writes: ((paragraph: string) => DocumentOp[])[];
  /** Its first answer waits for this. */
  after?: Promise<unknown>;
};

/** Two edit sessions on one paragraph, each with its own model. */
async function editTogether(
  first: Agent,
  second: Agent,
  { typing = false, delayMs = 5, lost = 0 } = {}
) {
  const snapshot = (await markdownToLoroSnapshot(TEXT))!;
  const { server, join } = syncService(snapshot, delayMs, lost);
  const paragraph = (await toXml(snapshot)).match(/<p id="([^"]+)"/)![1]!;
  const turn = documentTurn();
  const read: string[][] = [[], []];

  const run = (agent: Agent, index: number) => {
    let calls = 0;
    return runEditSession({
      source: join(),
      documentId: DOC,
      prompt: 'edit it',
      mode: 'fast',
      turn,
      typingAnimations: typing,
      sleep: () => new Promise((resolve) => setTimeout(resolve, 1)),
      runner: () => {
        const write = agent.writes[Math.min(calls, agent.writes.length - 1)]!;
        calls++;
        return write(paragraph);
      },
      models: {
        fast: new MockLanguageModelV3({
          modelId: 'mock',
          doGenerate: async ({ prompt }) => {
            read[index]!.push(JSON.stringify(prompt.at(-1)));
            await agent.after;
            return {
              content: [
                {
                  type: 'tool-call' as const,
                  toolCallId: `call-${read[index]!.length}`,
                  toolName: 'runCode',
                  input: JSON.stringify({ code: 'x', snippets: [] }),
                },
              ],
              finishReason: { unified: 'tool-calls' as const, raw: undefined },
              usage,
              warnings: [],
            };
          },
        }),
      },
    });
  };
  const running = [run(first, 0), run(second, 1)] as const;
  const outcomes = await Promise.allSettled(running);
  const text = (await toXml(server.export({ mode: 'snapshot' })))
    .replace(/<[^>]+>/g, '')
    .trim();
  const errors = outcomes.map((o) =>
    o.status === 'rejected' ? String(o.reason) : ''
  );
  return { outcomes: outcomes.map((o) => o.status), errors, text, read };
}

const replace =
  (find: string, to: string) =>
  (node: string): DocumentOp[] => [
    { kind: 'replaceText', node, find, to, scope: { kind: 'all' } },
  ];
const append =
  (text: string) =>
  (node: string): DocumentOp[] => [{ kind: 'appendText', node, text }];
const rewrite =
  (text: string) =>
  (node: string): DocumentOp[] => [{ kind: 'setText', node, text }];

describe('two agents editing one paragraph', () => {
  for (const typing of [false, true]) {
    describe(typing ? 'with typing' : 'at once', () => {
      it('keeps both changes to different words', async () => {
        const { outcomes, text } = await editTogether(
          { writes: [replace('beta', 'release')] },
          { writes: [replace('ten', 'twenty')] },
          { typing }
        );
        expect(outcomes).toEqual(['fulfilled', 'fulfilled']);
        expect(text).toBe('We ship the release in Q3 with twenty customers.');
      });

      it('keeps both added sentences whole', async () => {
        const { outcomes, text } = await editTogether(
          { writes: [append(' First agent.')] },
          { writes: [append(' Second agent.')] },
          { typing }
        );
        expect(outcomes).toEqual(['fulfilled', 'fulfilled']);
        expect([
          `${TEXT} First agent. Second agent.`,
          `${TEXT} Second agent. First agent.`,
        ]).toContain(text);
      });

      it('changes one word once and tells the later agent it is gone', async () => {
        const { outcomes, text, read } = await editTogether(
          { writes: [replace('Q3', 'Q4')] },
          { writes: [replace('Q3', 'Q1')] },
          { typing }
        );
        expect(outcomes.toSorted()).toEqual(['fulfilled', 'rejected']);
        expect([
          'We ship the beta in Q4 with ten customers.',
          'We ship the beta in Q1 with ten customers.',
        ]).toContain(text);
        expect(read.flat().some((prompt) => prompt.includes('error:'))).toBe(
          true
        );
      });

      it('shows an agent the change its rewrite would discard', async () => {
        const { outcomes, text, read } = await editTogether(
          { writes: [replace('Q3', 'Q4')] },
          {
            writes: [
              rewrite('The beta ships in Q3.'),
              rewrite('The beta ships in Q4.'),
            ],
            // It read the document before the first agent wrote.
            after: new Promise((resolve) =>
              setTimeout(resolve, typing ? 600 : 100)
            ),
          },
          { typing }
        );
        expect(outcomes).toEqual(['fulfilled', 'fulfilled']);
        expect(read[1]).toHaveLength(2);
        expect(read[1]![1]).toContain('in Q4 with ten customers');
        expect(text).toBe('The beta ships in Q4.');
      });

      it('never mixes two rewrites', async () => {
        const { text } = await editTogether(
          { writes: [rewrite('Rewritten by the first one.')] },
          { writes: [rewrite('Another text from the second.')] },
          { typing }
        );
        expect([
          'Rewritten by the first one.',
          'Another text from the second.',
        ]).toContain(text);
      });
    });
  }

  it('keeps its turn until the server has stored the write', async () => {
    const { outcomes, text } = await editTogether(
      { writes: [replace('Q3', 'Q4')] },
      { writes: [replace('Q3', 'Q1')] },
      { lost: 2 }
    );
    expect(outcomes.toSorted()).toEqual(['fulfilled', 'rejected']);
    expect([
      'We ship the beta in Q4 with ten customers.',
      'We ship the beta in Q1 with ten customers.',
    ]).toContain(text);
  });

  it('says to read the document first when a write was never confirmed', async () => {
    const { errors, text } = await editTogether(
      { writes: [replace('beta', 'release')] },
      { writes: [replace('ten', 'twenty')] },
      { lost: Number.POSITIVE_INFINITY }
    );
    for (const error of errors)
      expect(error).toContain('read it before editing again');
    expect(text).toBe(TEXT);
  });

  it('reads what the server holds before it writes, however late that arrives', async () => {
    const { text } = await editTogether(
      { writes: [append(' First agent.')] },
      { writes: [append(' Second agent.')] },
      { delayMs: 2_000 }
    );
    expect([
      `${TEXT} First agent. Second agent.`,
      `${TEXT} Second agent. First agent.`,
    ]).toContain(text);
  });
});
