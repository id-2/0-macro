import type {
  IndexedLocalFile,
  KbLocalFolderScanResult,
  KbLocalFolderSyncDeps,
} from '@app/lib/tauri/kb-local-index';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createKbLocalFolderSync } from './local-folder-sync';

const native = vi.hoisted(() => ({
  invoke: vi.fn<(cmd: string, args?: unknown) => Promise<unknown>>(),
  listen: vi.fn(async () => () => {}),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: native.invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: native.listen }));
vi.mock('@service-storage/client', () => ({ storageServiceClient: {} }));
vi.mock('../queries/use-kb', () => ({ invalidateKbAll: vi.fn() }));

function file(relativePath: string, sha: string): IndexedLocalFile {
  return {
    relativePath,
    externalPath: `/notes/${relativePath}`,
    fileName: relativePath,
    fileType: 'md',
    byteSize: 3,
    mtimeMs: 1,
    contentSha256: sha,
    extractedText: `text ${sha}`,
  };
}

function scan(...files: IndexedLocalFile[]): KbLocalFolderScanResult {
  return {
    summary: {
      folderId: 'folder-1',
      folderName: 'notes',
      rootPath: '/notes',
      fileCount: files.length,
      scannedAtMs: 1,
      complete: true,
    },
    deltas: files.map((f) => ({
      kind: 'added',
      relativePath: f.relativePath,
      externalPath: f.externalPath,
      previousSha256: null,
      file: f,
    })),
  };
}

function fakeDeps() {
  let next = 0;
  const created: { databaseId?: string; groupId?: string }[] = [];
  const deps: KbLocalFolderSyncDeps = {
    createRecord: vi.fn(async (command) => {
      created.push({
        databaseId: command.databaseId,
        groupId: command.groupId,
      });
      // Yield so overlapping syncs would interleave without the queue.
      await Promise.resolve();
      next += 1;
      return { id: `doc-${next}` };
    }),
    updateRecordContent: vi.fn(async () => true),
    deleteRecord: vi.fn(async () => {}),
  };
  return { deps, created };
}

describe('createKbLocalFolderSync', () => {
  beforeEach(() => {
    localStorage.clear();
    native.invoke.mockReset();
  });

  it('serializes overlapping watcher reports so a file is created once', async () => {
    const { deps } = fakeDeps();
    const sync = createKbLocalFolderSync(deps);
    const report = scan(file('a.md', 'sha-a'));

    await Promise.all([sync.applyChange(report), sync.applyChange(report)]);

    expect(deps.createRecord).toHaveBeenCalledTimes(1);
    expect(sync.folders().map((f) => f.folderId)).toEqual(['folder-1']);
    expect(sync.syncing()).toBe(false);
  });

  it('files later watcher additions where the folder was added', async () => {
    const { deps, created } = fakeDeps();
    const sync = createKbLocalFolderSync(deps);
    native.invoke.mockResolvedValueOnce(scan(file('a.md', 'sha-a')));

    await sync.addFolder({ databaseId: 'db-1', groupId: 'group-1' });
    await sync.applyChange(scan(file('b.md', 'sha-b')));

    expect(created).toEqual([
      { databaseId: 'db-1', groupId: 'group-1' },
      { databaseId: 'db-1', groupId: 'group-1' },
    ]);
  });

  it('removes records of files deleted while no KB view was open', async () => {
    const { deps } = fakeDeps();
    const sync = createKbLocalFolderSync(deps);
    await sync.applyChange(scan(file('a.md', 'sha-a'), file('b.md', 'sha-b')));

    native.invoke.mockImplementation(async (cmd) => {
      if (cmd === 'list_kb_local_folders') return [scan().summary];
      if (cmd === 'list_kb_local_folder_files') {
        return scan(file('a.md', 'sha-a'));
      }
      throw new Error(`unexpected ${cmd}`);
    });
    const stop = await sync.start();
    stop();

    expect(deps.deleteRecord).toHaveBeenCalledExactlyOnceWith('doc-2');
    expect(deps.createRecord).toHaveBeenCalledTimes(2);
    expect(native.listen).toHaveBeenCalledOnce();
  });

  it('forgets a folder only after the desktop app stops indexing it', async () => {
    const { deps } = fakeDeps();
    const sync = createKbLocalFolderSync(deps);
    await sync.applyChange(scan(file('a.md', 'sha-a')));
    native.invoke.mockResolvedValueOnce(true);

    expect(await sync.removeFolder('folder-1')).toBe(true);

    expect(sync.folders()).toEqual([]);
    expect(localStorage.getItem('kb-local-index:folder-1')).toBeNull();
    expect(deps.deleteRecord).not.toHaveBeenCalled();
  });
});
