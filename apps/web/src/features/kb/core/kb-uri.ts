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

/** Format raw payload byte counts cleanly for inspector & row displays. */
export function formatByteSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 1024) return `${Math.max(0, bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
