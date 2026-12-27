// Side-chat web model: ported title numbering (MIT DeepSeek), link projection,
// `/side` branching orchestration, side reply, and delete-data cleanup.

import type {
  Host,
  ObjectRef,
  ProjectedJournalEntry,
} from '@rox-one/extension-sdk';
import { setActiveSidePane } from './refresh';

export const LINKS_PREFIX = 'links/';
export const CHILD_PREFIX = 'child/';
export const OP_PREFIX = 'op/';

export interface SideLink {
  readonly sourceId: string;
  readonly childId: string;
  readonly branchMessageId: string;
  readonly title: string;
  readonly createdAt: string;
  readonly actingSessionId?: string;
  readonly copiedTurns?: number;
  readonly upToTurn?: number;
  readonly closed?: boolean;
}

export interface BranchMessage {
  readonly id: string;
  readonly text: string;
  readonly completed: boolean;
  readonly turn?: number;
}

export interface BranchConversationInput {
  readonly source: ObjectRef<'agent-session'>;
  readonly sourceOrigin: 'main' | 'side' | 'subagent';
  readonly messages: readonly BranchMessage[];
  readonly branchMessageId?: string;
  readonly teamId?: string;
  readonly upToTurn?: number;
  readonly operationId: string;
}

export interface BranchOutcome {
  readonly link: SideLink;
  readonly copiedMessageIds: readonly string[];
}

/**
 * Ported from DeepSeek Harness `client-ui-sidechat/src/client/control.ts:20-30` (MIT).
 * Preserves ASCII `(N)` and full-width `（N）` numbering; unnumbered starts with ` (1)`.
 */
export function incrementedTitle(title: string): string {
  const ascii = /^(.*?)\((\d+)\)$/u.exec(title);
  if (ascii?.[1] !== undefined && ascii[2] !== undefined) {
    return `${ascii[1]}(${BigInt(ascii[2]) + 1n})`;
  }
  const fullWidth = /^(.*?)（(\d+)）$/u.exec(title);
  if (fullWidth?.[1] !== undefined && fullWidth[2] !== undefined) {
    return `${fullWidth[1]}（${BigInt(fullWidth[2]) + 1n}）`;
  }
  return `${title} (1)`;
}

/** Ported from `client-ui-sidechat/src/client/control.ts:33-37` (MIT). */
export function increasedForkTitle(
  title: string,
  taken: ReadonlySet<string>
): string {
  let next = incrementedTitle(title);
  while (taken.has(next)) next = incrementedTitle(next);
  return next;
}

export async function listSideLinks(
  host: Host,
  sourceId: string
): Promise<readonly SideLink[]> {
  const prefix = `${LINKS_PREFIX}${sourceId}/`;
  const cap = host.settings.get<number>('max-links-per-source') ?? 50;
  const keys = await host.storage.list({
    prefix,
    limit: Math.max(1, Math.min(100, cap)),
  });
  const out: SideLink[] = [];
  for (const key of keys) {
    const entry = await host.storage.get<SideLink>(key);
    if (entry?.value && entry.value.sourceId === sourceId) {
      out.push(entry.value);
    }
  }
  out.sort(
    (a, b) =>
      a.createdAt.localeCompare(b.createdAt) ||
      a.childId.localeCompare(b.childId)
  );
  return out;
}

export async function getChildBacklink(
  host: Host,
  childId: string
): Promise<SideLink | undefined> {
  const entry = await host.storage.get<SideLink>(`${CHILD_PREFIX}${childId}`);
  return entry?.value;
}

/** Converts projected journal entries from `host.data.sessions.journal` into branchable messages. */
export function messagesFromJournal(
  entries: readonly ProjectedJournalEntry[]
): BranchMessage[] {
  return entries
    .filter(
      (entry) =>
        (entry.kind === 'user_prompt' || entry.kind === 'agent_message') &&
        typeof entry.text === 'string' &&
        entry.text.trim().length > 0
    )
    .map((entry) => ({
      id: entry.entryId,
      text: entry.text ?? '',
      completed: entry.status !== 'running' && entry.status !== 'pending',
      turn: entry.turn,
    }));
}

/** Loads the redacted transcript projection for a session when `sessions.read` is granted. */
export async function loadSideTranscript(
  host: Host,
  sessionId: string,
  limit = 100
): Promise<readonly ProjectedJournalEntry[]> {
  if (!host.permissions.has('sessions.read')) {
    throw new Error('PERMISSION_DENIED');
  }
  return host.data.sessions.journal(sessionId, { limit });
}

/**
 * Forks a side conversation via `host.data.sessions.fork` without mutating the source,
 * records forward and reverse backlinks, and sets the active side pane.
 */
export async function branchIntoSideChat(
  host: Host,
  input: BranchConversationInput
): Promise<BranchOutcome> {
  if (
    !host.permissions.has('sessions.read') ||
    !host.permissions.has('sessions.start')
  ) {
    throw new Error('PERMISSION_DENIED');
  }
  if (input.sourceOrigin === 'side') {
    throw new Error('SIDE_SOURCE');
  }
  if (input.sourceOrigin === 'subagent') {
    throw new Error('SUBAGENT_SOURCE');
  }
  const completed = input.messages.filter((m) => m.completed);
  if (completed.length === 0) {
    throw new Error('NO_STARTED_TURN');
  }
  const cutIndex =
    input.branchMessageId !== undefined
      ? completed.findIndex((m) => m.id === input.branchMessageId)
      : completed.length - 1;
  if (cutIndex < 0) {
    throw new Error('BRANCH_MESSAGE_NOT_FOUND');
  }
  const inherited = completed.slice(0, cutIndex + 1);
  const cutMsg = inherited[cutIndex]!;

  // Verify caller can read source via host broker before forking child.
  await host.data.sessions.get(input.source.id);
  const existing = await host.data.sessions.list({ limit: 100 });
  const taken = new Set(existing.map((s) => s.ref.title));
  const title = increasedForkTitle(input.source.title, taken);
  const upToTurn = input.upToTurn ?? cutMsg.turn ?? cutIndex + 1;

  const forked = await host.data.sessions.fork({
    sourceSessionId: input.source.id,
    teamId: input.teamId ?? host.context.profileId,
    upToTurn,
    title,
  });

  const link: SideLink = {
    sourceId: input.source.id,
    childId: forked.sessionId,
    branchMessageId: cutMsg.id,
    title,
    createdAt: new Date().toISOString(),
    actingSessionId: forked.actingSessionId,
    copiedTurns: forked.copiedTurns,
    upToTurn,
  };
  await host.storage.set(
    `${LINKS_PREFIX}${link.sourceId}/${link.childId}`,
    link
  );
  await host.storage.set(`${CHILD_PREFIX}${link.childId}`, link);

  setActiveSidePane({
    sourceId: link.sourceId,
    childId: link.childId,
    branchMessageId: link.branchMessageId,
    title: link.title,
    upToTurn: link.upToTurn,
    copiedTurns: link.copiedTurns,
  });

  return {
    link,
    copiedMessageIds: inherited.map((m) => m.id),
  };
}

/** Sends a reply into the active side branch via `host.data.sessions.submit`, leaving source untouched. */
export async function sendSideReply(
  host: Host,
  childId: string,
  text: string,
  turn = 1
): Promise<void> {
  if (!host.permissions.has('sessions.write')) {
    throw new Error('PERMISSION_DENIED');
  }
  const trimmed = text.trim();
  if (trimmed.length === 0) return;
  const link = await getChildBacklink(host, childId);
  if (!link) throw new Error('NOT_A_SIDE_BRANCH');
  await host.data.sessions.submit({
    sessionId: childId,
    turn,
    cardId: `side-reply-${childId}-${turn}`,
    value: { text: trimmed },
  });
}

/** Returns to the main dialog by closing the split side pane while preserving links and child history. */
export function returnToMainDialog(): void {
  setActiveSidePane(undefined);
}

/** Removes all package storage keys on delete-data; created conversations stay openable. */
export async function deleteExtensionData(host: Host): Promise<number> {
  let removed = 0;
  for (const prefix of [LINKS_PREFIX, CHILD_PREFIX, OP_PREFIX]) {
    const keys = await host.storage.list({ prefix, limit: 500 });
    for (const key of keys) {
      await host.storage.delete(key);
      removed += 1;
    }
  }
  return removed;
}
