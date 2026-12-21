import {
  clearKbLocalFolderRecords,
  type KbLocalFolderRecords,
  type KbLocalFolderScanResult,
  type KbLocalFolderSummary,
  type KbLocalFolderSyncDeps,
  type KbLocalFolderSyncSummary,
  listenKbLocalIndexChanges,
  listKbLocalFolderFiles,
  listKbLocalFolders,
  loadKbLocalFolderRecords,
  pickKbLocalFolder,
  reconcileKbLocalFolder,
  saveKbLocalFolderRecords,
  syncKbLocalFolderDeltas,
  unregisterKbLocalFolder,
} from '@app/lib/tauri/kb-local-index';
import { throwOnErr } from '@core/util/result';
import { storageServiceClient } from '@service-storage/client';
import { createSignal } from 'solid-js';
import { invalidateKbAll } from '../queries/use-kb';

/** KB API calls the local folder sync writes through. */
export const kbLocalFolderSyncDeps: KbLocalFolderSyncDeps = {
  createRecord: (command) =>
    throwOnErr(() => storageServiceClient.kb.createRecord(command)),
  async updateRecordContent(documentId, content) {
    const result = await storageServiceClient.kb.updateRecord(documentId, {
      content,
    });
    if (result.isOk()) return true;
    if (result.error.some((error) => error.code === 'NOT_FOUND')) return false;
    throw new Error(result.error.map((error) => error.message).join('; '));
  },
  async deleteRecord(documentId) {
    const result = await storageServiceClient.deleteDocument({ documentId });
    if (
      result.isErr() &&
      !result.error.some((error) => error.code === 'NOT_FOUND')
    ) {
      throw new Error(result.error.map((error) => error.message).join('; '));
    }
  },
};

function changedAny(summary: KbLocalFolderSyncSummary): boolean {
  return summary.added + summary.modified + summary.removed > 0;
}

/** Database and group that records of a folder are filed into. */
export interface KbLocalFolderTarget {
  databaseId?: string;
  groupId?: string;
}

const TARGET_STORAGE_PREFIX = 'kb-local-index-target:';

/**
 * Keeps KB records in step with the desktop app's watched local folders.
 * One instance is shared by every mounted KB view; syncs run one at a time so
 * a watcher burst never creates the same file twice.
 */
export function createKbLocalFolderSync(
  deps: KbLocalFolderSyncDeps,
  storage: () => Storage = () => localStorage
) {
  const [folders, setFolders] = createSignal<KbLocalFolderSummary[]>([]);
  const [syncing, setSyncing] = createSignal(false);
  let queue: Promise<unknown> = Promise.resolve();
  let pending = 0;
  let users = 0;
  let listening: Promise<() => void> | undefined;

  function enqueue<T>(task: () => Promise<T>): Promise<T> {
    pending += 1;
    setSyncing(true);
    const run = queue.then(task).finally(() => {
      pending -= 1;
      if (pending === 0) setSyncing(false);
    });
    queue = run.catch(() => undefined);
    return run;
  }

  function loadTarget(folderId: string): KbLocalFolderTarget {
    try {
      const raw = storage().getItem(`${TARGET_STORAGE_PREFIX}${folderId}`);
      return raw ? (JSON.parse(raw) as KbLocalFolderTarget) : {};
    } catch {
      return {};
    }
  }

  async function applyToFolder(
    folderId: string,
    sync: (
      records: KbLocalFolderRecords,
      folderDeps: KbLocalFolderSyncDeps
    ) => Promise<KbLocalFolderSyncSummary>
  ): Promise<KbLocalFolderSyncSummary> {
    const records = loadKbLocalFolderRecords(folderId, storage());
    try {
      return await sync(records, { ...deps, ...loadTarget(folderId) });
    } finally {
      // Persist the records written before a failure so a retry skips them.
      saveKbLocalFolderRecords(folderId, records, storage());
    }
  }

  function upsertFolder(summary: KbLocalFolderSummary) {
    setFolders((current) => [
      ...current.filter((folder) => folder.folderId !== summary.folderId),
      summary,
    ]);
  }

  function applyChange(result: KbLocalFolderScanResult) {
    return enqueue(async () => {
      upsertFolder(result.summary);
      const summary = await applyToFolder(
        result.summary.folderId,
        (records, folderDeps) =>
          syncKbLocalFolderDeltas(result.deltas, records, folderDeps)
      );
      if (changedAny(summary)) await invalidateKbAll();
      return summary;
    });
  }

  function reconcileAll() {
    return enqueue(async () => {
      const registered = await listKbLocalFolders();
      setFolders(registered);
      let changed = false;
      for (const folder of registered) {
        const snapshot = await listKbLocalFolderFiles(folder.folderId);
        if (!snapshot) continue;
        const summary = await applyToFolder(
          folder.folderId,
          (records, folderDeps) =>
            reconcileKbLocalFolder(snapshot, records, folderDeps)
        );
        changed ||= changedAny(summary);
      }
      if (changed) await invalidateKbAll();
    });
  }

  /** Subscribe to watcher reports and reconcile edits made while unmounted. */
  async function start(): Promise<() => void> {
    users += 1;
    if (!listening) {
      listening = listenKbLocalIndexChanges((result) => {
        void applyChange(result).catch((error: unknown) => {
          console.error('kb local folder sync failed', error);
        });
      });
      try {
        await listening;
      } catch (error) {
        listening = undefined;
        users -= 1;
        throw error;
      }
      await reconcileAll();
    }
    let stopped = false;
    return () => {
      if (stopped) return;
      stopped = true;
      users -= 1;
      if (users === 0 && listening) {
        void listening.then((stop) => stop());
        listening = undefined;
      }
    };
  }

  /** Pick a folder, index it in place and create a record per file. */
  async function addFolder(
    target: KbLocalFolderTarget = {}
  ): Promise<KbLocalFolderSyncSummary | null> {
    const result = await pickKbLocalFolder();
    if (!result) return null;
    return await enqueue(async () => {
      const { folderId } = result.summary;
      upsertFolder(result.summary);
      storage().setItem(
        `${TARGET_STORAGE_PREFIX}${folderId}`,
        JSON.stringify(target)
      );
      const summary = await applyToFolder(folderId, (records, folderDeps) =>
        syncKbLocalFolderDeltas(result.deltas, records, folderDeps)
      );
      await invalidateKbAll();
      return summary;
    });
  }

  /** Stop indexing a folder; its records stay in the KB, files are untouched. */
  function removeFolder(folderId: string): Promise<boolean> {
    return enqueue(async () => {
      const removed = await unregisterKbLocalFolder(folderId);
      if (removed) {
        clearKbLocalFolderRecords(folderId, storage());
        storage().removeItem(`${TARGET_STORAGE_PREFIX}${folderId}`);
        setFolders((current) =>
          current.filter((folder) => folder.folderId !== folderId)
        );
      }
      return removed;
    });
  }

  return {
    folders,
    syncing,
    start,
    applyChange,
    reconcileAll,
    addFolder,
    removeFolder,
  };
}

export type KbLocalFolderSync = ReturnType<typeof createKbLocalFolderSync>;

let shared: KbLocalFolderSync | undefined;

/** Shared desktop folder sync used by the KB views. */
export function kbLocalFolderSync(): KbLocalFolderSync {
  shared ??= createKbLocalFolderSync(kbLocalFolderSyncDeps);
  return shared;
}
