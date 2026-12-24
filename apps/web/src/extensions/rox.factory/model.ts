// Data model and storage helpers for `rox.factory`.

import type { Host } from '@rox-one/extension-sdk';

export type FactoryRole =
  | 'planner'
  | 'builder'
  | 'qa'
  | 'designer'
  | 'reviewer'
  | 'security';

export type VerdictOutcome = 'approved' | 'changes_requested' | 'blocked';

export interface FactoryTask {
  readonly id: string;
  readonly title: string;
  readonly role: FactoryRole;
  readonly prRef?: string;
  readonly blocked: boolean;
  readonly blockedReason?: string;
}

export interface VerdictRecord {
  readonly id: string;
  readonly taskId: string;
  readonly prRef: string;
  readonly role: FactoryRole;
  readonly outcome: VerdictOutcome;
  readonly note: string;
  readonly recordedAt: string;
}

export interface FactoryState {
  readonly tasks: readonly FactoryTask[];
  readonly verdicts: readonly VerdictRecord[];
}

export const FACTORY_STORAGE_KEY = 'factory/state';

export const FACTORY_ROLES: readonly FactoryRole[] = [
  'planner',
  'builder',
  'qa',
  'designer',
  'reviewer',
  'security',
];

export const DEFAULT_FACTORY_STATE: FactoryState = {
  tasks: [
    {
      id: 'FAC-101',
      title: 'Scope token rotation spec',
      role: 'planner',
      blocked: false,
    },
    {
      id: 'FAC-102',
      title: 'Implement retry queue',
      role: 'builder',
      prRef: 'PR-412',
      blocked: false,
    },
    {
      id: 'FAC-103',
      title: 'Verify migration rollback',
      role: 'qa',
      prRef: 'PR-409',
      blocked: true,
      blockedReason: 'Waiting for staging fixture',
    },
    {
      id: 'FAC-104',
      title: 'Audit layout contrast',
      role: 'designer',
      blocked: false,
    },
    {
      id: 'FAC-105',
      title: 'Review API bounds checks',
      role: 'reviewer',
      prRef: 'PR-415',
      blocked: false,
    },
    {
      id: 'FAC-106',
      title: 'Threat model webhook auth',
      role: 'security',
      prRef: 'PR-418',
      blocked: true,
      blockedReason: 'Missing signature test vector',
    },
  ],
  verdicts: [
    {
      id: 'vrd-1',
      taskId: 'FAC-105',
      prRef: 'PR-415',
      role: 'reviewer',
      outcome: 'approved',
      note: 'All boundary checks verified.',
      recordedAt: '2026-12-21T10:00:00Z',
    },
    {
      id: 'vrd-2',
      taskId: 'FAC-106',
      prRef: 'PR-418',
      role: 'security',
      outcome: 'blocked',
      note: 'Require HMAC replay window test before merge.',
      recordedAt: '2026-12-21T10:15:00Z',
    },
  ],
};

export function isFactoryRole(value: string): value is FactoryRole {
  return (FACTORY_ROLES as readonly string[]).includes(value);
}

export function filterFactoryTasks(
  tasks: readonly FactoryTask[],
  blockedOnly: boolean
): FactoryTask[] {
  return blockedOnly ? tasks.filter((task) => task.blocked) : [...tasks];
}

export function groupTasksByRole(
  tasks: readonly FactoryTask[]
): Record<FactoryRole, FactoryTask[]> {
  const lanes: Record<FactoryRole, FactoryTask[]> = {
    planner: [],
    builder: [],
    qa: [],
    designer: [],
    reviewer: [],
    security: [],
  };
  for (const task of tasks) {
    lanes[task.role].push(task);
  }
  return lanes;
}

export async function loadFactoryState(host: Host): Promise<FactoryState> {
  const stored = await host.storage.get<FactoryState>(FACTORY_STORAGE_KEY);
  return stored?.value && Array.isArray(stored.value.tasks)
    ? stored.value
    : DEFAULT_FACTORY_STATE;
}

export async function saveFactoryState(
  host: Host,
  state: FactoryState
): Promise<void> {
  await host.storage.set(FACTORY_STORAGE_KEY, state);
}
