// Client-side model for `rox.agent.session-resume`.

import type { Host } from '@macro-inc/extension-sdk';

export type ResumeStatus =
  | 'awaiting-decision'
  | 'queued'
  | 'resuming'
  | 'resumed'
  | 'failed';

export interface ResumeMarkerView {
  readonly sessionId: string;
  readonly title: string;
  readonly turnActionId: string;
  readonly attempts: number;
  readonly status: ResumeStatus;
  readonly errorCode?: string | null;
  readonly errorDetail?: string | null;
}

export interface ResumeStatusResult {
  readonly items: readonly ResumeMarkerView[];
}

export function isValidConcurrency(n: number): boolean {
  return Number.isInteger(n) && n >= 1 && n <= 4;
}

export async function loadMarkers(host: Host): Promise<ResumeMarkerView[]> {
  const keys = await host.storage.list({ prefix: 'marker/', limit: 100 });
  const items: ResumeMarkerView[] = [];
  for (const key of keys) {
    const rec = await host.storage.get<ResumeMarkerView>(key);
    if (rec?.value) items.push(rec.value);
  }
  return items;
}

export async function confirmResume(
  host: Host,
  sessionIds: readonly string[]
): Promise<void> {
  for (const sid of sessionIds) {
    const rec = await host.storage.get<ResumeMarkerView>(`marker/${sid}`);
    if (!rec?.value || rec.value.status !== 'awaiting-decision') continue;
    await host.storage.set(
      `marker/${sid}`,
      { ...rec.value, status: 'queued' },
      { ifRevision: rec.revision }
    );
    await host.storage.set(`queue/${sid}`, {
      sessionId: sid,
      turnActionId: rec.value.turnActionId,
      manual: true,
    });
  }
}

export async function dismissResume(
  host: Host,
  sessionIds: readonly string[]
): Promise<void> {
  for (const sid of sessionIds) {
    await host.storage.delete(`marker/${sid}`);
    await host.storage.delete(`queue/${sid}`);
  }
}
