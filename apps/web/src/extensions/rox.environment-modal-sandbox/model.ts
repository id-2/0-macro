// Client-side model for `rox.environment-modal-sandbox`.

import type { Host } from '@rox-one/extension-sdk';

export type SandboxStatus =
  | 'creating'
  | 'running'
  | 'stopped'
  | 'snapshotting'
  | 'destroyed'
  | 'detached';

export interface SandboxSnapshot {
  readonly snapshotId: string;
  readonly label: string;
  readonly createdAt: string;
}

export interface ModalSandboxRecord {
  readonly sandboxId: string;
  readonly label: string;
  readonly image: string;
  readonly status: SandboxStatus;
  readonly idleTimeoutSecs: number;
  readonly snapshots: readonly SandboxSnapshot[];
}

export const SECRET_REF_PREFIX = 'secret_ref:';
const SAFE_SECRET_REF_PATTERN = /^secret_ref:[A-Za-z0-9][A-Za-z0-9._-]{0,111}$/;
const RAW_TOKEN_MARKERS = ['sk-', 'ak-', 'as-', 'pk-', 'ghp_', 'xoxb-'];

/**
 * Validates that a credential reference uses opaque `secret_ref:<id>` form.
 * Never logs, stores, or echoes rejected values.
 */
export function isValidModalSecretRef(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return false;
  if (!SAFE_SECRET_REF_PATTERN.test(trimmed)) return false;
  const lower = trimmed.toLowerCase();
  for (const marker of RAW_TOKEN_MARKERS) {
    if (lower.includes(marker)) return false;
  }
  return true;
}

/** Optional setting variant: empty means not configured yet. */
export function isValidOptionalModalSecretRef(raw: string): boolean {
  if (raw.trim().length === 0) return true;
  return isValidModalSecretRef(raw);
}

export function clampIdleTimeout(raw: number): number {
  if (!Number.isFinite(raw)) return 600;
  return Math.max(60, Math.min(3600, Math.round(raw)));
}

export async function loadSandboxes(host: Host): Promise<ModalSandboxRecord[]> {
  const keys = await host.storage.list({ prefix: 'sandboxes/' });
  const records: ModalSandboxRecord[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<ModalSandboxRecord>(key);
    if (stored?.value) records.push(stored.value);
  }
  return records.sort((a, b) => a.sandboxId.localeCompare(b.sandboxId));
}

export async function queueSandboxAction(
  host: Host,
  sandboxId: string,
  action: 'create' | 'start' | 'stop' | 'snapshot' | 'restore' | 'destroy',
  extra?: { label?: string; snapshotId?: string; image?: string }
): Promise<void> {
  await host.storage.set(`actions/${sandboxId}/${action}`, {
    sandboxId,
    action,
    label: extra?.label ?? null,
    snapshotId: extra?.snapshotId ?? null,
    image: extra?.image ?? null,
    requestedAt: Date.now(),
  });
}

export async function deleteSandboxRecord(
  host: Host,
  sandboxId: string
): Promise<void> {
  await host.storage.delete(`sandboxes/${sandboxId}`);
}
