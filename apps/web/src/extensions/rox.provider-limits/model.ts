// Client-side model for `rox.provider-limits` (B10).
import type { Host } from '@rox-one/extension-sdk';

export type WindowKind = 'five-hour' | 'daily' | 'weekly' | 'custom';
export type QuotaLevel = 'normal' | 'warn' | 'critical' | 'unknown';
export type CollectorKind =
  | 'runtime'
  | 'api-balance'
  | 'header-rate-limit'
  | 'manual-snapshot';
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

export interface ProviderCollectorSpec {
  readonly provider: string;
  readonly kind: CollectorKind;
  readonly defaultWindow: WindowKind;
  readonly requiresSecretRef: boolean;
  readonly allowedHost: string | null;
}

export interface RateLimitHeaderSample {
  readonly provider: string;
  readonly headers: Readonly<Record<string, string | undefined>>;
  readonly observedAt: string;
  readonly warnAtPercent?: number;
}

export interface QuotaAggregateSummary {
  readonly total: number;
  readonly normal: number;
  readonly warn: number;
  readonly critical: number;
  readonly unknown: number;
  readonly errors: number;
}

export const CRITICAL_THRESHOLD_PCT = 95;

export const DEFAULT_COLLECTOR_SPECS: readonly ProviderCollectorSpec[] = [
  {
    provider: 'claude-code',
    kind: 'runtime',
    defaultWindow: 'weekly',
    requiresSecretRef: false,
    allowedHost: null,
  },
  {
    provider: 'codex',
    kind: 'runtime',
    defaultWindow: 'weekly',
    requiresSecretRef: false,
    allowedHost: null,
  },
  {
    provider: 'deepseek',
    kind: 'api-balance',
    defaultWindow: 'custom',
    requiresSecretRef: true,
    allowedHost: 'api.deepseek.com',
  },
  {
    provider: 'openai',
    kind: 'header-rate-limit',
    defaultWindow: 'daily',
    requiresSecretRef: false,
    allowedHost: 'api.openai.com',
  },
  {
    provider: 'anthropic',
    kind: 'header-rate-limit',
    defaultWindow: 'five-hour',
    requiresSecretRef: false,
    allowedHost: 'api.anthropic.com',
  },
];

export function classifyLevel(
  usedPercent: number | null,
  warnAtPercent = 80
): QuotaLevel {
  if (usedPercent === null || !Number.isFinite(usedPercent)) return 'unknown';
  if (usedPercent >= CRITICAL_THRESHOLD_PCT) return 'critical';
  if (usedPercent >= warnAtPercent) return 'warn';
  return 'normal';
}

function readHeader(
  headers: Readonly<Record<string, string | undefined>>,
  name: string
): string | undefined {
  const lower = name.toLowerCase();
  for (const [k, v] of Object.entries(headers)) {
    if (k.toLowerCase() === lower && v !== undefined && v.trim().length > 0) {
      return v.trim();
    }
  }
  return undefined;
}

function parsePositiveNumber(raw: string | undefined): number | null {
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

function parseNonNegativeNumber(raw: string | undefined): number | null {
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
}

/**
 * Parses standard OpenAI (`x-ratelimit-*`) and Anthropic (`anthropic-ratelimit-*`)
 * response headers into a `ProviderReading`. Missing or zero limits produce
 * `unknown` rather than inventing 0% or 100%.
 */
export function parseRateLimitHeaders(
  sample: RateLimitHeaderSample
): ProviderReading {
  const warnAt = sample.warnAtPercent ?? 80;
  const reqLimit =
    parsePositiveNumber(
      readHeader(sample.headers, 'x-ratelimit-limit-requests')
    ) ??
    parsePositiveNumber(
      readHeader(sample.headers, 'anthropic-ratelimit-requests-limit')
    );
  const reqRemaining =
    parseNonNegativeNumber(
      readHeader(sample.headers, 'x-ratelimit-remaining-requests')
    ) ??
    parseNonNegativeNumber(
      readHeader(sample.headers, 'anthropic-ratelimit-requests-remaining')
    );
  const reqReset =
    readHeader(sample.headers, 'x-ratelimit-reset-requests') ??
    readHeader(sample.headers, 'anthropic-ratelimit-requests-reset') ??
    null;

  const tokLimit =
    parsePositiveNumber(
      readHeader(sample.headers, 'x-ratelimit-limit-tokens')
    ) ??
    parsePositiveNumber(
      readHeader(sample.headers, 'anthropic-ratelimit-tokens-limit')
    );
  const tokRemaining =
    parseNonNegativeNumber(
      readHeader(sample.headers, 'x-ratelimit-remaining-tokens')
    ) ??
    parseNonNegativeNumber(
      readHeader(sample.headers, 'anthropic-ratelimit-tokens-remaining')
    );
  const tokReset =
    readHeader(sample.headers, 'x-ratelimit-reset-tokens') ??
    readHeader(sample.headers, 'anthropic-ratelimit-tokens-reset') ??
    null;

  const windows: QuotaWindow[] = [];
  if (reqLimit !== null && reqRemaining !== null) {
    const remPct = Math.round(
      Math.max(0, Math.min(1, reqRemaining / reqLimit)) * 100
    );
    windows.push({
      kind: 'five-hour',
      remainingPercent: remPct,
      usedPercent: 100 - remPct,
      resetsAt: reqReset,
    });
  }
  if (tokLimit !== null && tokRemaining !== null) {
    const remPct = Math.round(
      Math.max(0, Math.min(1, tokRemaining / tokLimit)) * 100
    );
    windows.push({
      kind: 'daily',
      remainingPercent: remPct,
      usedPercent: 100 - remPct,
      resetsAt: tokReset,
    });
  }

  if (windows.length === 0) {
    return {
      provider: sample.provider,
      status: 'unknown',
      level: 'unknown',
      source: 'headers',
      windows: [
        {
          kind: 'custom',
          remainingPercent: null,
          usedPercent: null,
          resetsAt: reqReset ?? tokReset,
        },
      ],
      lastUpdatedAt: sample.observedAt,
      errorCode: null,
    };
  }

  const worstUsed = Math.max(...windows.map((w) => w.usedPercent ?? 0));
  return {
    provider: sample.provider,
    status: 'ok',
    level: classifyLevel(worstUsed, warnAt),
    source: 'headers',
    windows,
    lastUpdatedAt: sample.observedAt,
    errorCode: null,
  };
}

/** Counts readings by level without averaging percentages across providers. */
export function summarizeReadings(
  readings: readonly ProviderReading[]
): QuotaAggregateSummary {
  let normal = 0;
  let warn = 0;
  let critical = 0;
  let unknown = 0;
  let errors = 0;
  for (const reading of readings) {
    if (reading.errorCode) errors += 1;
    switch (reading.level) {
      case 'normal':
        normal += 1;
        break;
      case 'warn':
        warn += 1;
        break;
      case 'critical':
        critical += 1;
        break;
      default:
        unknown += 1;
        break;
    }
  }
  return { total: readings.length, normal, warn, critical, unknown, errors };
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
