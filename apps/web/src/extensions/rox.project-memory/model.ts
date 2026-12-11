// Client model for `rox.project-memory` (B05): project-scoped reads, soft delete, delete-data.

import type { Host } from '@macro-inc/extension-sdk';

export type MemoryKind =
  | 'fact'
  | 'preference'
  | 'decision'
  | 'procedure'
  | 'episode'
  | 'reference';

export interface ProjectMemoryRecord {
  readonly id: string;
  readonly projectId: string;
  readonly name: string;
  readonly summary: string;
  readonly kind: MemoryKind;
  readonly pinned: boolean;
  readonly importance: number;
  readonly version: number;
  readonly source: {
    readonly kind: string;
    readonly reference: string;
    readonly authorAgent: string;
    readonly provider: string;
  };
  readonly deletedAt?: number | null;
}

export async function loadProjectMemories(
  host: Host,
  projectId: string
): Promise<ProjectMemoryRecord[]> {
  const prefix = `memory/${projectId}/`;
  const keys = await host.storage.list({ prefix });
  const records: ProjectMemoryRecord[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<ProjectMemoryRecord>(key);
    if (!stored?.value) continue;
    if (stored.value.projectId !== projectId) continue;
    if (stored.value.deletedAt !== null && stored.value.deletedAt !== undefined)
      continue;
    records.push(stored.value);
  }
  return records.sort(
    (a, b) => Number(b.pinned) - Number(a.pinned) || b.importance - a.importance
  );
}

export async function forgetProjectMemory(
  host: Host,
  projectId: string,
  recordId: string
): Promise<boolean> {
  const key = `memory/${projectId}/${recordId}`;
  const stored = await host.storage.get<ProjectMemoryRecord>(key);
  if (!stored?.value || stored.value.projectId !== projectId) return false;
  await host.storage.set(
    key,
    {
      ...stored.value,
      version: stored.value.version + 1,
      deletedAt: Date.now(),
    },
    { ifRevision: stored.revision }
  );
  return true;
}

export async function deleteAllProjectMemoryData(host: Host): Promise<number> {
  const keys = await host.storage.list();
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
