// Data model and helpers for `rox.dream`.

import type { Host } from '@rox-one/extension-sdk';

export type DreamStatus =
  | 'pending_review'
  | 'applied'
  | 'discarded'
  | 'restored';

export interface DreamBackup {
  readonly id: string;
  readonly createdAt: string;
  readonly entryCount: number;
  readonly note: string;
}

export interface DreamState {
  readonly status: DreamStatus;
  readonly patch: string;
  readonly additions: number;
  readonly deletions: number;
  readonly backups: readonly DreamBackup[];
  readonly lastRunAt: string;
}

export const DREAM_STORAGE_KEY = 'dream/state';

export const DEFAULT_DREAM_STATE: DreamState = {
  status: 'pending_review',
  lastRunAt: '2026-12-21T03:00:00Z',
  additions: 2,
  deletions: 3,
  patch: [
    '--- a/memory/index.md',
    '+++ b/memory/index.md',
    '@@ -1,4 +1,3 @@',
    '-Fact: build uses bun test in apps/web',
    '-Fact: unit tests run via vitest under apps/web',
    '+Fact: apps/web unit tests run via bunx --cwd apps/web vitest run',
    '-Note: temporary migration branch opened',
    '+Decision: keep extension manifests at version 0.2',
  ].join('\n'),
  backups: [
    {
      id: 'bkp-20261221-01',
      createdAt: '2026-12-21T03:00:00Z',
      entryCount: 42,
      note: 'Pre-consolidation snapshot',
    },
    {
      id: 'bkp-20261220-01',
      createdAt: '2026-12-20T03:00:00Z',
      entryCount: 39,
      note: 'Nightly scheduled backup',
    },
  ],
};

export async function loadDreamState(host: Host): Promise<DreamState> {
  const stored = await host.storage.get<DreamState>(DREAM_STORAGE_KEY);
  return stored?.value && typeof stored.value.status === 'string'
    ? stored.value
    : DEFAULT_DREAM_STATE;
}

export async function saveDreamState(
  host: Host,
  state: DreamState
): Promise<void> {
  await host.storage.set(DREAM_STORAGE_KEY, state);
}
