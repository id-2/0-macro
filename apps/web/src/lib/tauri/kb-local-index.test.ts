import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import { describe, expect, it } from 'vitest';
import {
  type KbLocalIndexDelta,
  listKbLocalFolders,
  pickKbLocalFolder,
  rescanKbLocalFolder,
  syncKbLocalFolderDeltas,
  unregisterKbLocalFolder,
} from './kb-local-index';

describe('kb-local-index desktop bridge', () => {
  it('syncs added, modified, and removed deltas into KB record payloads', async () => {
    const captured: CreateKbRecordCommand[] = [];
    const removedPaths: string[] = [];

    const deltas: KbLocalIndexDelta[] = [
      {
        kind: 'added',
        relativePath: 'notes/design.md',
        externalPath: '/vault/notes/design.md',
        previousSha256: null,
        file: {
          relativePath: 'notes/design.md',
          externalPath: '/vault/notes/design.md',
          fileName: 'design.md',
          fileType: 'md',
          byteSize: 42,
          mtimeMs: 1_700_000_000_000,
          contentSha256: 'sha-design-v1',
          extractedText: '# Design\n\nIndexed directly in place.',
        },
      },
      {
        kind: 'modified',
        relativePath: 'data/diagram.png',
        externalPath: '/vault/data/diagram.png',
        previousSha256: 'sha-old',
        file: {
          relativePath: 'data/diagram.png',
          externalPath: '/vault/data/diagram.png',
          fileName: 'diagram.png',
          fileType: 'png',
          byteSize: 2048,
          mtimeMs: 1_700_000_005_000,
          contentSha256: 'sha-new',
          extractedText: '',
        },
      },
      {
        kind: 'removed',
        relativePath: 'notes/obsolete.txt',
        externalPath: '/vault/notes/obsolete.txt',
        previousSha256: 'sha-obsolete',
        file: null,
      },
    ];

    const summary = await syncKbLocalFolderDeltas(deltas, {
      databaseId: 'db-1',
      groupId: 'grp-1',
      createOrUpdateRecord: async (cmd) => {
        captured.push(cmd);
      },
      onRemovedPath: (delta) => {
        removedPaths.push(delta.relativePath);
      },
    });

    expect(summary).toEqual({ added: 1, modified: 1, removed: 1 });
    expect(removedPaths).toEqual(['notes/obsolete.txt']);
    expect(captured).toHaveLength(2);
    expect(captured[0]).toMatchObject({
      title: 'design.md',
      fileType: 'md',
      content: '# Design\n\nIndexed directly in place.',
      sourceUrl: 'file:///vault/notes/design.md',
      databaseId: 'db-1',
      groupId: 'grp-1',
      tags: ['local-index', 'md'],
    });
    expect(captured[1]?.content).toContain('sha-new');
    expect(captured[1]?.tags).toEqual(['local-index', 'png']);
  });

  it('degrades cleanly when running inside an older native binary lacking the commands', async () => {
    const olderBinaryInvoke = (async (cmd: string) => {
      throw new Error(`Command ${cmd} not found`);
    }) as typeof import('@tauri-apps/api/core').invoke;

    expect(await pickKbLocalFolder(olderBinaryInvoke)).toBeNull();
    expect(
      await rescanKbLocalFolder('kb-folder-1', olderBinaryInvoke)
    ).toBeNull();
    expect(await listKbLocalFolders(olderBinaryInvoke)).toEqual([]);
    expect(
      await unregisterKbLocalFolder('kb-folder-1', olderBinaryInvoke)
    ).toBe(false);
  });
});
