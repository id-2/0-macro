// Persistent checklist model and helpers for `rox.agent-checklists`.

import type { Host } from '@rox-one/extension-sdk';

export const CHECKLISTS_STORAGE_PREFIX = 'checklists.v1:';

export interface ChecklistItem {
  readonly id: string;
  readonly label: string;
  readonly done: boolean;
  readonly updatedAtMs: number;
}

export interface ChecklistStats {
  readonly done: number;
  readonly total: number;
  readonly percent: number;
}

export function checklistKey(scopeId: string): string {
  const clean = scopeId.trim() || 'default';
  return `${CHECKLISTS_STORAGE_PREFIX}${clean}`;
}

export function computeChecklistStats(
  items: readonly ChecklistItem[]
): ChecklistStats {
  const total = items.length;
  if (total === 0) return { done: 0, total: 0, percent: 0 };
  const done = items.filter((item) => item.done).length;
  return {
    done,
    total,
    percent: Math.round((done / total) * 100),
  };
}

export function addChecklistItem(
  items: readonly ChecklistItem[],
  label: string,
  nowMs: number
): ChecklistItem[] {
  const clean = label.trim();
  if (!clean) return [...items];
  const next: ChecklistItem = {
    id: `chk-${nowMs}-${items.length}`,
    label: clean.slice(0, 240),
    done: false,
    updatedAtMs: nowMs,
  };
  return [...items, next];
}

export function toggleChecklistItem(
  items: readonly ChecklistItem[],
  id: string,
  nowMs: number
): ChecklistItem[] {
  return items.map((item) =>
    item.id === id ? { ...item, done: !item.done, updatedAtMs: nowMs } : item
  );
}

export function removeChecklistItem(
  items: readonly ChecklistItem[],
  id: string
): ChecklistItem[] {
  return items.filter((item) => item.id !== id);
}

function isChecklistItem(value: unknown): value is ChecklistItem {
  if (typeof value !== 'object' || value === null) return false;
  const row = value as Record<string, unknown>;
  return (
    typeof row.id === 'string' &&
    typeof row.label === 'string' &&
    typeof row.done === 'boolean' &&
    typeof row.updatedAtMs === 'number'
  );
}

export async function loadChecklist(
  host: Host,
  scopeId: string
): Promise<ChecklistItem[]> {
  try {
    const stored = await host.storage.get<unknown>(checklistKey(scopeId));
    if (!stored || !Array.isArray(stored.value)) return [];
    return stored.value.filter(isChecklistItem);
  } catch {
    return [];
  }
}

export async function saveChecklist(
  host: Host,
  scopeId: string,
  items: readonly ChecklistItem[]
): Promise<void> {
  await host.storage.set(checklistKey(scopeId), [...items]);
}
