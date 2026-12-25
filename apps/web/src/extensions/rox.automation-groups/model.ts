// Data model and group operations for `rox.automation-groups`.

import type { Host } from '@rox-one/extension-sdk';

export const AUTOMATION_GROUPS_STORAGE_KEY = 'automation-groups.v1';

export type AutomationState = 'active' | 'paused';

export interface AutomationItem {
  readonly id: string;
  readonly name: string;
  readonly state: AutomationState;
  readonly lastRunAtMs?: number;
}

export interface AutomationGroup {
  readonly id: string;
  readonly name: string;
  readonly items: readonly AutomationItem[];
}

export const DEFAULT_AUTOMATION_GROUPS: readonly AutomationGroup[] = [
  {
    id: 'grp-daily',
    name: 'Daily ops',
    items: [
      { id: 'auto-digest', name: 'Morning digest', state: 'active' },
      { id: 'auto-triage', name: 'Issue triage', state: 'active' },
    ],
  },
  {
    id: 'grp-release',
    name: 'Release checks',
    items: [{ id: 'auto-smoke', name: 'Smoke verification', state: 'paused' }],
  },
];

export function createGroup(
  groups: readonly AutomationGroup[],
  name: string,
  nowMs: number
): AutomationGroup[] {
  const clean = name.trim();
  if (!clean) return [...groups];
  const slug = clean
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 24);
  return [
    ...groups,
    {
      id: `grp-${slug || 'group'}-${nowMs}`,
      name: clean.slice(0, 120),
      items: [],
    },
  ];
}

export function renameGroup(
  groups: readonly AutomationGroup[],
  groupId: string,
  nextName: string
): AutomationGroup[] {
  const clean = nextName.trim();
  if (!clean) return [...groups];
  return groups.map((group) =>
    group.id === groupId ? { ...group, name: clean.slice(0, 120) } : group
  );
}

export function moveAutomationItem(
  groups: readonly AutomationGroup[],
  itemId: string,
  targetGroupId: string
): AutomationGroup[] {
  let moved: AutomationItem | undefined;
  const targetExists = groups.some((group) => group.id === targetGroupId);
  if (!targetExists) return [...groups];

  const stripped = groups.map((group) => {
    const found = group.items.find((item) => item.id === itemId);
    if (found) moved = found;
    return {
      ...group,
      items: group.items.filter((item) => item.id !== itemId),
    };
  });
  if (!moved) return [...groups];
  const itemToInsert = moved;
  return stripped.map((group) =>
    group.id === targetGroupId
      ? { ...group, items: [...group.items, itemToInsert] }
      : group
  );
}

export function setGroupState(
  groups: readonly AutomationGroup[],
  groupId: string,
  state: AutomationState
): AutomationGroup[] {
  return groups.map((group) =>
    group.id === groupId
      ? {
          ...group,
          items: group.items.map((item) => ({ ...item, state })),
        }
      : group
  );
}

export function markGroupRunAll(
  groups: readonly AutomationGroup[],
  groupId: string,
  nowMs: number
): AutomationGroup[] {
  return groups.map((group) =>
    group.id === groupId
      ? {
          ...group,
          items: group.items.map((item) =>
            item.state === 'active' ? { ...item, lastRunAtMs: nowMs } : item
          ),
        }
      : group
  );
}

function isAutomationGroup(value: unknown): value is AutomationGroup {
  if (typeof value !== 'object' || value === null) return false;
  const row = value as Record<string, unknown>;
  return (
    typeof row.id === 'string' &&
    typeof row.name === 'string' &&
    Array.isArray(row.items)
  );
}

export async function loadAutomationGroups(
  host: Host
): Promise<AutomationGroup[]> {
  try {
    const stored = await host.storage.get<unknown>(
      AUTOMATION_GROUPS_STORAGE_KEY
    );
    if (!stored || !Array.isArray(stored.value)) {
      return [...DEFAULT_AUTOMATION_GROUPS];
    }
    const valid = stored.value.filter(isAutomationGroup);
    return valid.length > 0 ? valid : [...DEFAULT_AUTOMATION_GROUPS];
  } catch {
    return [...DEFAULT_AUTOMATION_GROUPS];
  }
}

export async function saveAutomationGroups(
  host: Host,
  groups: readonly AutomationGroup[]
): Promise<void> {
  await host.storage.set(AUTOMATION_GROUPS_STORAGE_KEY, [...groups]);
}
