import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import { invoke } from '@tauri-apps/api/core';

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

/** Sync incremental `added` / `modified` / `removed` local folder deltas into Knowledge Base records. */
export async function syncKbLocalFolderDeltas(
  deltas: readonly KbLocalIndexDelta[],
  deps: {
    createOrUpdateRecord: (command: CreateKbRecordCommand) => Promise<unknown>;
    onRemovedPath?: (delta: KbLocalIndexDelta) => Promise<void> | void;
    databaseId?: string;
    groupId?: string;
  }
): Promise<KbLocalFolderSyncSummary> {
  let added = 0;
  let modified = 0;
  let removed = 0;

  for (const delta of deltas) {
    if (delta.kind === 'removed') {
      removed += 1;
      await deps.onRemovedPath?.(delta);
      continue;
    }
    if (!delta.file) {
      continue;
    }
    const command = buildIndexedFileKbRecordCommand(delta.file, {
      databaseId: deps.databaseId,
      groupId: deps.groupId,
    });
    await deps.createOrUpdateRecord(command);
    if (delta.kind === 'added') {
      added += 1;
    } else {
      modified += 1;
    }
  }

  return { added, modified, removed };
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

/** List all local folders registered in the current desktop session. */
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
