import { match } from 'ts-pattern';

/** What the library can be narrowed to. */
export const KB_RECORD_TYPES = [
  'document',
  'quote',
  'pdf',
  'image',
  'web',
  'email',
] as const;
export type KbRecordType = (typeof KB_RECORD_TYPES)[number];

/** The part of a library search a record type decides. */
export interface KbTypeFilter {
  fileTypes?: string[];
  quotes?: boolean;
}

function typeFilter(type: KbRecordType): KbTypeFilter {
  return (
    match(type)
      // A quote card is a document too; it is listed as a quote only.
      .with('document', () => ({
        fileTypes: ['md', 'markdown', 'txt', 'docx', 'doc'],
        quotes: false,
      }))
      .with('quote', () => ({ quotes: true }))
      .with('pdf', () => ({ fileTypes: ['pdf'] }))
      .with('image', () => ({
        fileTypes: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg'],
      }))
      // Pages saved from a link are stored as Markdown, so they are documents.
      .with('web', () => ({ fileTypes: ['html', 'htm'] }))
      .with('email', () => ({ fileTypes: ['eml'] }))
      .exhaustive()
  );
}

/**
 * The search filter for a record type, within the file types a Smart Group
 * already allows. Undefined when the two have nothing in common: an empty
 * `fileTypes` would ask the server for every type instead of none.
 */
export function kbTypeFilter(
  type: KbRecordType | undefined,
  within: readonly string[] = []
): KbTypeFilter | undefined {
  const filter = type ? typeFilter(type) : {};
  if (within.length === 0) return filter;
  if (!filter.fileTypes) return { ...filter, fileTypes: [...within] };
  const allowed = new Set(
    within.map((item) => item.trim().replace(/^\.+/, '').toLowerCase())
  );
  const fileTypes = filter.fileTypes.filter((item) => allowed.has(item));
  return fileTypes.length > 0 ? { ...filter, fileTypes } : undefined;
}
