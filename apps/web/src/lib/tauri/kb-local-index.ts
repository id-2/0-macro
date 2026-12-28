import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type KbLocalIndexDeltaKind = 'added' | 'modified' | 'removed';

export interface IndexedLocalFile {
  relativePath: string;
  externalPath: string;
  fileName: string;
  fileType: string;
  byteSize: number;
  mtimeMs: number;
  contentSha256: string;
  extractedText: string;
}

export interface KbLocalIndexDelta {
  kind: KbLocalIndexDeltaKind;
  relativePath: string;
  externalPath: string;
  previousSha256: string | null;
  file: IndexedLocalFile | null;
}

export interface KbLocalFolderSummary {
  folderId: string;
  folderName: string;
  rootPath: string;
  fileCount: number;
  scannedAtMs: number;
  /**
   * Whether the scan saw every file, so that a missing one was deleted. Absent
   * in desktop builds that can't tell.
   */
  complete?: boolean;
}

export interface KbLocalFolderScanResult {
  summary: KbLocalFolderSummary;
  deltas: KbLocalIndexDelta[];
}

export interface KbLocalFolderSyncSummary {
  added: number;
  modified: number;
  removed: number;
}

function isMissingNativeCommandError(error: unknown): boolean {
  const message =
    error instanceof Error
      ? error.message
      : typeof error === 'string'
        ? error
        : '';
  return /Command\s+[a-z0-9_]+\s+not\s+found/i.test(message);
}

/** Build a Knowledge Base record creation payload for an `added` or `modified` indexed local file. */
export function buildIndexedFileKbRecordCommand(
  file: IndexedLocalFile,
  options?: { databaseId?: string; groupId?: string }
): CreateKbRecordCommand {
  const tags = ['local-index'];
  if (file.fileType) {
    tags.push(file.fileType.toLowerCase());
  }
  const content =
    file.extractedText.trim().length > 0
      ? file.extractedText
      : `# ${file.fileName}\n\n- **Indexed Path:** \`${file.relativePath}\`\n- **SHA-256:** \`${file.contentSha256}\`\n- **Bytes:** ${file.byteSize}`;

  return {
    title: file.fileName,
    fileName: file.fileName,
    fileType: file.fileType || 'txt',
    content,
    sourceUrl: `file://${file.externalPath}`,
    captureSource: 'upload',
    databaseId: options?.databaseId,
    groupId: options?.groupId,
    tags,
  };
}

/** KB record created for one indexed file, keyed by its relative path. */
export interface KbLocalIndexedRecord {
  documentId: string;
  contentSha256: string;
}

/** Records of one indexed folder, by forward-slash relative path. */
export type KbLocalFolderRecords = Record<string, KbLocalIndexedRecord>;

export interface KbLocalFolderSyncDeps {
  createRecord: (command: CreateKbRecordCommand) => Promise<{ id: string }>;
  /** Replace a record's text; resolves `false` when the record no longer exists. */
  updateRecordContent: (
    documentId: string,
    content: string
  ) => Promise<boolean>;
  deleteRecord: (documentId: string) => Promise<void>;
  databaseId?: string;
  groupId?: string;
}

/**
 * Apply `added` / `modified` / `removed` deltas to the folder's KB records.
 * Unchanged files (same SHA-256 as their record) are skipped, so replaying a
 * full snapshot is idempotent. Mutates and returns `records`.
 */
export async function syncKbLocalFolderDeltas(
  deltas: readonly KbLocalIndexDelta[],
  records: KbLocalFolderRecords,
  deps: KbLocalFolderSyncDeps
): Promise<KbLocalFolderSyncSummary> {
  let added = 0;
  let modified = 0;
  let removed = 0;

  for (const delta of deltas) {
    const existing = records[delta.relativePath];
    if (delta.kind === 'removed') {
      if (existing) {
        await deps.deleteRecord(existing.documentId);
        delete records[delta.relativePath];
        removed += 1;
      }
      continue;
    }
    const file = delta.file;
    if (!file || existing?.contentSha256 === file.contentSha256) continue;

    const command = buildIndexedFileKbRecordCommand(file, {
      databaseId: deps.databaseId,
      groupId: deps.groupId,
    });
    if (
      existing &&
      (await deps.updateRecordContent(
        existing.documentId,
        command.content ?? ''
      ))
    ) {
      existing.contentSha256 = file.contentSha256;
      modified += 1;
      continue;
    }
    const created = await deps.createRecord(command);
    records[delta.relativePath] = {
      documentId: created.id,
      contentSha256: file.contentSha256,
    };
    added += 1;
  }

  return { added, modified, removed };
}

/**
 * Reconcile records with a folder's full file list (`list_kb_local_folder_files`):
 * new or changed files are synced and records whose file is gone are removed.
 * Nothing is removed after a scan that may have missed files, or when the
 * folder turns up empty, as one on a disconnected disk does.
 */
export async function reconcileKbLocalFolder(
  snapshot: KbLocalFolderScanResult,
  records: KbLocalFolderRecords,
  deps: KbLocalFolderSyncDeps
): Promise<KbLocalFolderSyncSummary> {
  const present = new Set(snapshot.deltas.map((delta) => delta.relativePath));
  const removable = snapshot.summary.complete === true && present.size > 0;
  const gone: KbLocalIndexDelta[] = Object.keys(records)
    .filter((relativePath) => removable && !present.has(relativePath))
    .map((relativePath) => ({
      kind: 'removed',
      relativePath,
      externalPath: '',
      previousSha256: records[relativePath]?.contentSha256 ?? null,
      file: null,
    }));
  return await syncKbLocalFolderDeltas(
    [...snapshot.deltas, ...gone],
    records,
    deps
  );
}

const RECORDS_STORAGE_PREFIX = 'kb-local-index:';

/** Load the persisted record map of a folder (empty when missing or unreadable). */
export function loadKbLocalFolderRecords(
  folderId: string,
  storage: Storage = localStorage
): KbLocalFolderRecords {
  const raw = storage.getItem(`${RECORDS_STORAGE_PREFIX}${folderId}`);
  if (!raw) return {};
  try {
    const parsed: unknown = JSON.parse(raw);
    return parsed && typeof parsed === 'object'
      ? (parsed as KbLocalFolderRecords)
      : {};
  } catch {
    return {};
  }
}

export function saveKbLocalFolderRecords(
  folderId: string,
  records: KbLocalFolderRecords,
  storage: Storage = localStorage
): void {
  storage.setItem(
    `${RECORDS_STORAGE_PREFIX}${folderId}`,
    JSON.stringify(records)
  );
}

export function clearKbLocalFolderRecords(
  folderId: string,
  storage: Storage = localStorage
): void {
  storage.removeItem(`${RECORDS_STORAGE_PREFIX}${folderId}`);
}

/** Webview event the desktop app emits after a watched folder changed on disk. */
export const KB_LOCAL_INDEX_CHANGED_EVENT = 'kb-local-index://changed';

/** Subscribe to watcher reports; resolves to the unsubscribe function. */
export async function listenKbLocalIndexChanges(
  onChange: (result: KbLocalFolderScanResult) => void
): Promise<() => void> {
  return await listen<KbLocalFolderScanResult>(
    KB_LOCAL_INDEX_CHANGED_EVENT,
    (event) => onChange(event.payload)
  );
}

/** Every indexed file of a registered folder as `added` deltas (for reconciliation). */
export async function listKbLocalFolderFiles(
  folderId: string,
  invokeFn: typeof invoke = invoke
): Promise<KbLocalFolderScanResult | null> {
  try {
    return await invokeFn<KbLocalFolderScanResult>(
      'list_kb_local_folder_files',
      { folderId }
    );
  } catch (error) {
    if (isMissingNativeCommandError(error)) {
      return null;
    }
    throw error;
  }
}

/** Open the native OS folder dialog to register and index a local folder in place. */
export async function pickKbLocalFolder(
  invokeFn: typeof invoke = invoke
): Promise<KbLocalFolderScanResult | null> {
  try {
    return await invokeFn<KbLocalFolderScanResult | null>(
      'pick_kb_local_folder'
    );
  } catch (error) {
    if (isMissingNativeCommandError(error)) {
      return null;
    }
    throw error;
  }
}

/** Rescan a registered local folder in place and return incremental `added`/`modified`/`removed` deltas. */
export async function rescanKbLocalFolder(
  folderId: string,
  invokeFn: typeof invoke = invoke
): Promise<KbLocalFolderScanResult | null> {
  try {
    return await invokeFn<KbLocalFolderScanResult>('rescan_kb_local_folder', {
      folderId,
    });
  } catch (error) {
    if (isMissingNativeCommandError(error)) {
      return null;
    }
    throw error;
  }
}

/** List all local folders registered for in-place indexing (restored across launches). */
export async function listKbLocalFolders(
  invokeFn: typeof invoke = invoke
): Promise<KbLocalFolderSummary[]> {
  try {
    return await invokeFn<KbLocalFolderSummary[]>('list_kb_local_folders');
  } catch (error) {
    if (isMissingNativeCommandError(error)) {
      return [];
    }
    throw error;
  }
}

/** Stop indexing a registered local folder without altering any files on disk. */
export async function unregisterKbLocalFolder(
  folderId: string,
  invokeFn: typeof invoke = invoke
): Promise<boolean> {
  try {
    return await invokeFn<boolean>('unregister_kb_local_folder', { folderId });
  } catch (error) {
    if (isMissingNativeCommandError(error)) {
      return false;
    }
    throw error;
  }
}
