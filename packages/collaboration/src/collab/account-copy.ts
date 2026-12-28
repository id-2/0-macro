import { BroadcastChannelChatter, type Chatter } from './chatter';
import { logSyncService } from './logger';
import type { RawUpdate } from './shared';
import { IDBSnapshotStore, LORO_SNAPSHOT_DB_NAME } from './snapshot-store';
import {
  BrowserWALStore,
  LORO_WAL_DB_NAME,
  moveUndelivered,
  scopesStartingWith,
  type WALEntry,
} from './wal';

const PAGE = crypto.randomUUID();

/**
 * Names one account's copy of a document in the browser's local stores. The
 * server credits an update to whoever sends it, so people who share a browser
 * must not send, or build on, each other's unsent edits. A page that does not
 * know its account shares its copy with no other page.
 *
 * Rows stored before copies had an owner are under the plain document id.
 */
export function accountScope(
  account: string | undefined,
  documentId: string
): string {
  return JSON.stringify(
    account ? [account.toLowerCase(), documentId] : [null, documentId, PAGE]
  );
}

/** One account's saved copy of a document in this browser. */
export type AccountCopy = {
  snapshots: IDBSnapshotStore<RawUpdate>;
  /** Edits the server has not accepted yet. */
  wal: BrowserWALStore<RawUpdate>;
  /** Reaches the account's other tabs on the document. */
  makeChatter: () => Chatter;
};

export function openAccountCopy(
  documentId: string,
  account: string | undefined
): AccountCopy {
  const scope = accountScope(account, documentId);
  return {
    snapshots: new IDBSnapshotStore(LORO_SNAPSHOT_DB_NAME, scope),
    wal: new BrowserWALStore(LORO_WAL_DB_NAME, scope),
    makeChatter: () => new BroadcastChannelChatter(scope),
  };
}

/**
 * Where edits without a known owner are: stored before copies had one, or by an
 * earlier page that did not know who was signed in.
 */
async function unownedScopes(documentId: string): Promise<string[]> {
  const unknown = await scopesStartingWith(
    LORO_WAL_DB_NAME,
    `${JSON.stringify([null, documentId]).slice(0, -1)},`
  );
  const own = accountScope(undefined, documentId);
  return [documentId, ...unknown.filter((scope) => scope !== own)];
}

/**
 * The document's unsent edits without a known owner, oldest first. Nobody can
 * tell whose they are, so an account never sends or deletes them unless its
 * person takes them with {@link takeUnownedEdits}.
 */
export async function findUnownedEdits(
  documentId: string
): Promise<WALEntry<RawUpdate>[]> {
  const stored = await Promise.all(
    (await unownedScopes(documentId)).map((scope) =>
      new BrowserWALStore<RawUpdate>(LORO_WAL_DB_NAME, scope).getAll()
    )
  );
  return stored
    .flat()
    .filter((entry) => !entry.delivered)
    .sort((a, b) => a.createdAt - b.createdAt);
}

/**
 * Makes the document's unowned edits `account`'s own. Its open tabs show and
 * send them as they do an edit made in another tab; otherwise they are sent
 * when the account next opens the document. Returns how many it took.
 */
export async function takeUnownedEdits(
  documentId: string,
  account: string
): Promise<number> {
  const scope = accountScope(account, documentId);
  const taken: RawUpdate[] = [];
  for (const from of await unownedScopes(documentId))
    taken.push(
      ...(await moveUndelivered<RawUpdate>(LORO_WAL_DB_NAME, from, scope))
    );
  const tabs = new BroadcastChannelChatter(scope);
  for (const data of taken) tabs.post({ type: 'update', data });
  tabs.close();
  logSyncService({
    documentId,
    level: 'info',
    context: { misc: { 'wal.taken': taken.length } },
    message: `WAL: account took ${taken.length} unowned entries`,
  });
  return taken.length;
}
