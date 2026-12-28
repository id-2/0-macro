import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import type { invoke } from '@tauri-apps/api/core';
import { describe, expect, it } from 'vitest';
import {
  type IndexedLocalFile,
  type KbLocalFolderRecords,
  type KbLocalFolderSyncDeps,
  type KbLocalIndexDelta,
  listKbLocalFolderFiles,
  listKbLocalFolders,
  loadKbLocalFolderRecords,
  pickKbLocalFolder,
  reconcileKbLocalFolder,
  rescanKbLocalFolder,
  saveKbLocalFolderRecords,
  syncKbLocalFolderDeltas,
  unregisterKbLocalFolder,
} from './kb-local-index';

function file(
  relativePath: string,
  contentSha256: string,
  extractedText = `text of ${relativePath}`
): IndexedLocalFile {
  const fileName = relativePath.split('/').pop() ?? relativePath;
  return {
    relativePath,
    externalPath: `/vault/${relativePath}`,
    fileName,
    fileType: fileName.split('.').pop() ?? '',
    byteSize: 42,
    mtimeMs: 1_700_000_000_000,
    contentSha256,
    extractedText,
  };
}

function delta(
  kind: KbLocalIndexDelta['kind'],
  relativePath: string,
  sha?: string,
  extractedText?: string
): KbLocalIndexDelta {
  return {
    kind,
    relativePath,
    externalPath: `/vault/${relativePath}`,
    previousSha256: null,
    file: sha ? file(relativePath, sha, extractedText) : null,
  };
}

function fakeKb(missing: string[] = []) {
  const created: CreateKbRecordCommand[] = [];
  const updated: Array<{ id: string; content: string }> = [];
  const deleted: string[] = [];
  const deps: KbLocalFolderSyncDeps = {
    databaseId: 'db-1',
    groupId: 'grp-1',
    createRecord: async (command) => {
      created.push(command);
      return { id: `doc-${created.length}` };
    },
    updateRecordContent: async (id, content) => {
      if (missing.includes(id)) return false;
      updated.push({ id, content });
      return true;
    },
    deleteRecord: async (id) => {
      deleted.push(id);
    },
  };
  return { deps, created, updated, deleted };
}

describe('kb-local-index desktop bridge', () => {
  it('creates, updates, and deletes records as files change', async () => {
    const kb = fakeKb();
    const records: KbLocalFolderRecords = {};

    const first = await syncKbLocalFolderDeltas(
      [
        delta('added', 'notes/design.md', 'sha-1', '# Design\n\nIn place.'),
        delta('added', 'data/diagram.png', 'sha-png', ''),
      ],
      records,
      kb.deps
    );
    expect(first).toEqual({ added: 2, modified: 0, removed: 0 });
    expect(kb.created[0]).toMatchObject({
      title: 'design.md',
      fileType: 'md',
      content: '# Design\n\nIn place.',
      sourceUrl: 'file:///vault/notes/design.md',
      databaseId: 'db-1',
      groupId: 'grp-1',
      tags: ['local-index', 'md'],
    });
    expect(kb.created[1]?.content).toContain('sha-png');
    expect(records['notes/design.md']).toEqual({
      documentId: 'doc-1',
      contentSha256: 'sha-1',
    });

    const second = await syncKbLocalFolderDeltas(
      [
        delta('modified', 'notes/design.md', 'sha-2', 'Revised.'),
        delta('removed', 'data/diagram.png'),
        delta('removed', 'never/indexed.txt'),
      ],
      records,
      kb.deps
    );
    expect(second).toEqual({ added: 0, modified: 1, removed: 1 });
    expect(kb.updated).toEqual([{ id: 'doc-1', content: 'Revised.' }]);
    expect(kb.deleted).toEqual(['doc-2']);
    expect(kb.created).toHaveLength(2);
    expect(Object.keys(records)).toEqual(['notes/design.md']);
    expect(records['notes/design.md']?.contentSha256).toBe('sha-2');
  });

  it('skips unchanged files and recreates records deleted from the KB', async () => {
    const kb = fakeKb(['doc-gone']);
    const records: KbLocalFolderRecords = {
      'same.md': { documentId: 'doc-same', contentSha256: 'sha-same' },
      'gone.md': { documentId: 'doc-gone', contentSha256: 'sha-old' },
    };

    const summary = await syncKbLocalFolderDeltas(
      [
        delta('added', 'same.md', 'sha-same'),
        delta('modified', 'gone.md', 'sha-new'),
      ],
      records,
      kb.deps
    );

    expect(summary).toEqual({ added: 1, modified: 0, removed: 0 });
    expect(kb.updated).toEqual([]);
    expect(kb.created).toHaveLength(1);
    expect(records['gone.md']).toEqual({
      documentId: 'doc-1',
      contentSha256: 'sha-new',
    });
  });

  it('reconciles a full snapshot, removing records whose files disappeared', async () => {
    const kb = fakeKb();
    const records: KbLocalFolderRecords = {
      'kept.md': { documentId: 'doc-kept', contentSha256: 'sha-kept' },
      'deleted-while-closed.md': {
        documentId: 'doc-deleted',
        contentSha256: 'sha-x',
      },
    };

    const summary = await reconcileKbLocalFolder(
      {
        summary: {
          folderId: 'kb-folder-1',
          folderName: 'vault',
          rootPath: '/vault',
          fileCount: 2,
          scannedAtMs: 0,
          complete: true,
        },
        deltas: [
          delta('added', 'kept.md', 'sha-kept'),
          delta('added', 'new.md', 'sha-new'),
        ],
      },
      records,
      kb.deps
    );

    expect(summary).toEqual({ added: 1, modified: 0, removed: 1 });
    expect(kb.deleted).toEqual(['doc-deleted']);
    expect(Object.keys(records).sort()).toEqual(['kept.md', 'new.md']);
  });

  it.each([
    ['the scan stopped early', false, ['kept.md']],
    ['the desktop app cannot tell', undefined, ['kept.md']],
    ['the folder turned up empty', true, []],
  ])('removes nothing when %s', async (_reason, complete, present) => {
    const kb = fakeKb();
    const records: KbLocalFolderRecords = {
      'kept.md': { documentId: 'doc-kept', contentSha256: 'sha-kept' },
      'missing.md': { documentId: 'doc-missing', contentSha256: 'sha-x' },
    };

    const summary = await reconcileKbLocalFolder(
      {
        summary: {
          folderId: 'kb-folder-1',
          folderName: 'vault',
          rootPath: '/vault',
          fileCount: present.length,
          scannedAtMs: 0,
          complete,
        },
        deltas: present.map((path) => delta('added', path, 'sha-kept')),
      },
      records,
      kb.deps
    );

    expect(summary).toEqual({ added: 0, modified: 0, removed: 0 });
    expect(kb.deleted).toEqual([]);
    expect(Object.keys(records).sort()).toEqual(['kept.md', 'missing.md']);
  });

  it('persists record maps per folder and tolerates corrupt storage', () => {
    const backing = new Map<string, string>();
    const storage = {
      getItem: (key: string) => backing.get(key) ?? null,
      setItem: (key: string, value: string) => backing.set(key, value),
      removeItem: (key: string) => backing.delete(key),
    } as unknown as Storage;

    const records = { 'a.md': { documentId: 'doc-a', contentSha256: 'sha-a' } };
    saveKbLocalFolderRecords('kb-folder-1', records, storage);
    expect(loadKbLocalFolderRecords('kb-folder-1', storage)).toEqual(records);
    expect(loadKbLocalFolderRecords('kb-folder-2', storage)).toEqual({});

    backing.set('kb-local-index:kb-folder-1', '{not json');
    expect(loadKbLocalFolderRecords('kb-folder-1', storage)).toEqual({});
  });

  it('degrades cleanly when running inside an older native binary lacking the commands', async () => {
    const olderBinaryInvoke = (async (cmd: string) => {
      throw new Error(`Command ${cmd} not found`);
    }) as typeof invoke;

    expect(await pickKbLocalFolder(olderBinaryInvoke)).toBeNull();
    expect(
      await rescanKbLocalFolder('kb-folder-1', olderBinaryInvoke)
    ).toBeNull();
    expect(
      await listKbLocalFolderFiles('kb-folder-1', olderBinaryInvoke)
    ).toBeNull();
    expect(await listKbLocalFolders(olderBinaryInvoke)).toEqual([]);
    expect(
      await unregisterKbLocalFolder('kb-folder-1', olderBinaryInvoke)
    ).toBe(false);
  });
});
