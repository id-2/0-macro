import { formatLocale } from '@app/lib/i18n';
import { parseKbItemLink } from '@core/util/roxAppUrl';

export const KB_URI_PREFIX = 'rox://kb/';

export type KbUriParseResult =
  | { kind: 'id'; id: string }
  | { kind: 'empty' }
  | { kind: 'invalid' };

/** Build the canonical `rox://kb/<document_id>` item link. */
export function buildKbUri(documentId: string): string {
  return `${KB_URI_PREFIX}${documentId.trim()}`;
}

/**
 * Check whether an input string uses a rejected legacy or foreign scheme
 * (`x-devonthink*` or `x-rox://`).
 */
export function isRejectedKbScheme(input: string): boolean {
  const lower = input.trim().toLowerCase();
  return lower.startsWith('x-devonthink') || lower.startsWith('x-rox://');
}

/**
 * Parse a `rox://kb/<document_id>` link or bare record query.
 * Explicitly rejects `x-devonthink*`, `x-rox://`, or other non-`rox://kb/` URLs.
 */
export function parseKbUri(input: string): KbUriParseResult {
  const trimmed = input.trim();
  if (!trimmed) return { kind: 'empty' };
  if (isRejectedKbScheme(trimmed)) return { kind: 'invalid' };

  const parsedId = parseKbItemLink(trimmed);
  if (parsedId !== null) return { kind: 'id', id: parsedId };

  if (trimmed.includes('://')) return { kind: 'invalid' };
  return { kind: 'empty' };
}

/** Format raw payload byte counts cleanly using the active locale. */
export function formatByteSize(
  bytes: number,
  locale: string = formatLocale()
): string {
  const safeBytes = Number.isFinite(bytes) ? Math.max(0, bytes) : 0;
  if (safeBytes < 1024) {
    return new Intl.NumberFormat(locale, {
      style: 'unit',
      unit: 'byte',
      unitDisplay: 'short',
      maximumFractionDigits: 0,
    }).format(safeBytes);
  }
  if (safeBytes < 1024 * 1024) {
    return new Intl.NumberFormat(locale, {
      style: 'unit',
      unit: 'kilobyte',
      unitDisplay: 'short',
      minimumFractionDigits: 1,
      maximumFractionDigits: 1,
    }).format(safeBytes / 1024);
  }
  return new Intl.NumberFormat(locale, {
    style: 'unit',
    unit: 'megabyte',
    unitDisplay: 'short',
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(safeBytes / (1024 * 1024));
}
