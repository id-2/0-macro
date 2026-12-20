/**
 * `composerSource` answers: the host checks what a package returned before a
 * row reaches a menu. The package gives data; the host owns the menu, search,
 * keyboard and insertion.
 */
import type { ComposerSourceRow } from '@rox-one/extension-sdk';

/** Most rows one source shows per answer (manifest `MAX_COMPOSER_SOURCE_ROWS`). */
export const MAX_COMPOSER_SOURCE_ROWS = 20;
/** How long a menu waits for one source before it shows the others. */
export const COMPOSER_SOURCE_DEADLINE_MS = 300;

const MAX_TEXT = 200;
const MAX_INSERT = 2000;

const text = (value: unknown, max: number): string | undefined =>
  typeof value === 'string' && value.trim() !== ''
    ? value.slice(0, max)
    : undefined;

/** Only `https:` and `mailto:` links; anything else is not inserted. */
function safeHref(value: unknown): string | undefined {
  const href = text(value, MAX_INSERT);
  if (!href) return undefined;
  try {
    const url = new URL(href);
    return url.protocol === 'https:' || url.protocol === 'mailto:'
      ? url.toString()
      : undefined;
  } catch {
    return undefined;
  }
}

function parseRow(value: unknown): ComposerSourceRow | undefined {
  if (typeof value !== 'object' || value === null) return undefined;
  const row = value as Record<string, unknown>;
  const id = text(row.id, MAX_TEXT);
  const label = text(row.label, MAX_TEXT);
  if (!id || !label) return undefined;
  const detail = text(row.detail, MAX_TEXT);
  const insert = row.insert as Record<string, unknown> | undefined;
  let parsedInsert: ComposerSourceRow['insert'];
  if (insert !== undefined) {
    if (typeof insert !== 'object' || insert === null) return undefined;
    if (insert.kind === 'link') {
      const href = safeHref(insert.href);
      if (!href) return undefined;
      parsedInsert = { kind: 'link', href };
    } else if (insert.kind === 'text') {
      const inserted = text(insert.text, MAX_INSERT);
      if (!inserted) return undefined;
      parsedInsert = { kind: 'text', text: inserted };
    } else {
      return undefined;
    }
  }
  return {
    id,
    label,
    ...(detail ? { detail } : {}),
    ...(parsedInsert ? { insert: parsedInsert } : {}),
  };
}

/**
 * The rows of one answer, at most {@link MAX_COMPOSER_SOURCE_ROWS}, or
 * undefined when the answer is not a list. A malformed row is dropped.
 */
export function parseComposerRows(
  value: unknown
): readonly ComposerSourceRow[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const rows: ComposerSourceRow[] = [];
  const seen = new Set<string>();
  for (const item of value) {
    if (rows.length >= MAX_COMPOSER_SOURCE_ROWS) break;
    const row = parseRow(item);
    if (!row || seen.has(row.id)) continue;
    seen.add(row.id);
    rows.push(row);
  }
  return rows;
}

/** The Markdown the host inserts for a row: a link stays readable without the package. */
export function composerRowMarkdown(row: ComposerSourceRow): string {
  const insert = row.insert;
  if (!insert) return row.label;
  if (insert.kind === 'text') return insert.text;
  const label = row.label.replace(/[[\]\\]/g, '\\$&');
  const href = insert.href.replace(/\(/g, '%28').replace(/\)/g, '%29');
  return `[${label}](${href})`;
}
