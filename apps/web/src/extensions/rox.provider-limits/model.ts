// Client-side model for `rox.provider-limits` (B10).
import type { Host } from '@macro-inc/extension-sdk';

export type WindowKind = 'five-hour' | 'daily' | 'weekly' | 'custom';
export type QuotaLevel = 'normal' | 'warn' | 'critical' | 'unknown';
export type ReadingStatus =
  | 'ok'
  | 'unknown'
  | 'key-rejected'
  | 'no-permission'
  | 'unreachable';

export interface QuotaWindow {
  readonly kind: WindowKind;
  readonly remainingPercent: number | null;
  readonly usedPercent: number | null;
  readonly resetsAt: string | null;
}

export interface ProviderReading {
  readonly provider: string;
  readonly status: ReadingStatus;
  readonly level: QuotaLevel;
  readonly source: string;
  readonly windows: readonly QuotaWindow[];
  readonly lastUpdatedAt: string | null;
  readonly errorCode: string | null;
}

export function isValidSecretRef(raw: string): boolean {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return true;
  return (
    trimmed.startsWith('secret_ref:') &&
    trimmed.length > 'secret_ref:'.length &&
    !trimmed.includes('sk-')
  );
}

export function pickDisplayWindow(
  reading: ProviderReading,
  preferred: WindowKind
): QuotaWindow | undefined {
  return (
    reading.windows.find((w) => w.kind === preferred) ?? reading.windows[0]
  );
}

export async function loadReadings(host: Host): Promise<ProviderReading[]> {
  const keys = await host.storage.list({ prefix: 'readings/' });
  const rows: ProviderReading[] = [];
  for (const key of keys) {
    const stored = await host.storage.get<ProviderReading>(key);
    if (stored) rows.push(stored.value);
  }
  return rows.sort((a, b) => a.provider.localeCompare(b.provider));
}

export async function deleteProviderLimitsData(host: Host): Promise<number> {
  const keys = await host.storage.list({ prefix: 'readings/' });
  for (const key of keys) {
    await host.storage.delete(key);
  }
  return keys.length;
}
