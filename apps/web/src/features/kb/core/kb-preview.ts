import { parseKbUri } from './kb-uri';

export type KbPreviewKind = 'pdf' | 'image' | 'markdown' | 'eml' | 'text';

const IMAGE_EXTENSIONS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif']);
const SAFE_IMAGE_MIMES = new Set([
  'image/png',
  'image/jpeg',
  'image/webp',
  'image/gif',
]);

function normalizeExt(fileType: string): string {
  return fileType.trim().replace(/^\./, '').toLowerCase();
}

function normalizeMimeBase(mimeType?: string | null): string {
  if (!mimeType) return '';
  return (mimeType.split(';')[0] ?? '').trim().toLowerCase();
}

/** Determine which rich preview surface to render for a KB record. */
export function resolveKbPreviewKind(input: {
  fileType: string;
  mimeType?: string | null;
  uploaded?: boolean;
  hasEmlHeaders?: boolean;
}): KbPreviewKind {
  const ext = normalizeExt(input.fileType);
  const mime = normalizeMimeBase(input.mimeType);
  const uploaded = Boolean(input.uploaded);

  if (uploaded && (ext === 'pdf' || mime === 'application/pdf')) {
    return 'pdf';
  }
  if (uploaded && (IMAGE_EXTENSIONS.has(ext) || SAFE_IMAGE_MIMES.has(mime))) {
    return 'image';
  }
  if (ext === 'md' || ext === 'markdown' || mime === 'text/markdown') {
    return 'markdown';
  }
  if (input.hasEmlHeaders || ext === 'eml' || mime === 'message/rfc822') {
    return 'eml';
  }
  return 'text';
}

/** Resolve a safe browser MIME type for creating object URLs from raw blob bytes. */
export function resolveBlobDownloadMime(
  fileType: string,
  mimeType?: string | null
): string {
  const mime = normalizeMimeBase(mimeType);
  if (mime.length > 0) return mime;
  const ext = normalizeExt(fileType);
  switch (ext) {
    case 'pdf':
      return 'application/pdf';
    case 'png':
      return 'image/png';
    case 'jpg':
    case 'jpeg':
      return 'image/jpeg';
    case 'webp':
      return 'image/webp';
    case 'gif':
      return 'image/gif';
    case 'md':
    case 'markdown':
      return 'text/markdown';
    case 'eml':
      return 'message/rfc822';
    case 'txt':
      return 'text/plain';
    default:
      return 'application/octet-stream';
  }
}

export type KbMarkdownInline =
  | { kind: 'text'; text: string }
  | { kind: 'code'; text: string }
  | { kind: 'strong'; text: string }
  | { kind: 'em'; text: string }
  | { kind: 'kb-link'; label: string; recordId: string; uri: string }
  | { kind: 'external-link'; label: string; href: string };

export type KbMarkdownBlock =
  | {
      kind: 'heading';
      level: 1 | 2 | 3 | 4 | 5 | 6;
      inlines: KbMarkdownInline[];
    }
  | { kind: 'paragraph'; inlines: KbMarkdownInline[] }
  | { kind: 'code'; language: string; code: string }
  | { kind: 'blockquote'; inlines: KbMarkdownInline[] }
  | { kind: 'unordered-list'; items: KbMarkdownInline[][] }
  | { kind: 'ordered-list'; items: KbMarkdownInline[][] }
  | { kind: 'hr' };

function isSafeExternalHref(href: string): boolean {
  const lower = href.trim().toLowerCase();
  return (
    lower.startsWith('https://') ||
    lower.startsWith('http://') ||
    lower.startsWith('mailto:')
  );
}

const INLINE_TOKEN_RE =
  /`([^`]+)`|\*\*([^*]+)\*\*|\*([^*\n]+)\*|\[([^\]]+)\]\(([^()\s]*(?:\([^()\s]*\)[^()\s]*)*)\)|(rox:\/\/kb\/[A-Za-z0-9_-]+)/gi;

/** Tokenize inline Markdown formatting into safe structured nodes (never raw HTML). */
export function parseKbInlineTokens(raw: string): KbMarkdownInline[] {
  if (!raw) return [];
  const tokens: KbMarkdownInline[] = [];
  let lastIndex = 0;

  for (const match of raw.matchAll(INLINE_TOKEN_RE)) {
    const idx = match.index ?? 0;
    if (idx > lastIndex) {
      tokens.push({ kind: 'text', text: raw.slice(lastIndex, idx) });
    }
    const [
      full,
      codeGroup,
      boldGroup,
      italicGroup,
      linkLabel,
      linkHref,
      bareKbUri,
    ] = match;

    if (codeGroup !== undefined) {
      tokens.push({ kind: 'code', text: codeGroup });
    } else if (boldGroup !== undefined) {
      tokens.push({ kind: 'strong', text: boldGroup });
    } else if (italicGroup !== undefined) {
      tokens.push({ kind: 'em', text: italicGroup });
    } else if (linkLabel !== undefined && linkHref !== undefined) {
      const kbParsed = parseKbUri(linkHref);
      if (kbParsed.kind === 'id') {
        tokens.push({
          kind: 'kb-link',
          label: linkLabel,
          recordId: kbParsed.id,
          uri: `rox://kb/${kbParsed.id}`,
        });
      } else if (isSafeExternalHref(linkHref)) {
        tokens.push({
          kind: 'external-link',
          label: linkLabel,
          href: linkHref.trim(),
        });
      } else {
        tokens.push({ kind: 'text', text: linkLabel });
      }
    } else if (bareKbUri !== undefined) {
      const kbParsed = parseKbUri(bareKbUri);
      if (kbParsed.kind === 'id') {
        tokens.push({
          kind: 'kb-link',
          label: bareKbUri,
          recordId: kbParsed.id,
          uri: `rox://kb/${kbParsed.id}`,
        });
      } else {
        tokens.push({ kind: 'text', text: full });
      }
    } else {
      tokens.push({ kind: 'text', text: full });
    }

    lastIndex = idx + full.length;
  }

  if (lastIndex < raw.length) {
    tokens.push({ kind: 'text', text: raw.slice(lastIndex) });
  }

  return tokens;
}

/** Parse Markdown text into structured blocks for safe Solid JSX rendering. */
export function parseKbMarkdown(source: string): KbMarkdownBlock[] {
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  const blocks: KbMarkdownBlock[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i] ?? '';
    const trimmed = line.trim();

    if (trimmed.length === 0) {
      i += 1;
      continue;
    }

    // Fenced code block
    if (trimmed.startsWith('```')) {
      const language = trimmed.slice(3).trim();
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !(lines[i] ?? '').trim().startsWith('```')) {
        codeLines.push(lines[i] ?? '');
        i += 1;
      }
      if (i < lines.length) i += 1;
      blocks.push({
        kind: 'code',
        language,
        code: codeLines.join('\n'),
      });
      continue;
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push({ kind: 'hr' });
      i += 1;
      continue;
    }

    // ATX Heading
    const headingMatch = trimmed.match(/^(#{1,6})\s+(.+)$/);
    if (headingMatch) {
      const level = Math.min(6, Math.max(1, headingMatch[1]?.length ?? 1)) as
        | 1
        | 2
        | 3
        | 4
        | 5
        | 6;
      blocks.push({
        kind: 'heading',
        level,
        inlines: parseKbInlineTokens(headingMatch[2] ?? ''),
      });
      i += 1;
      continue;
    }

    // Blockquote
    if (trimmed.startsWith('>')) {
      const quoteLines: string[] = [];
      while (i < lines.length && (lines[i] ?? '').trim().startsWith('>')) {
        quoteLines.push((lines[i] ?? '').trim().replace(/^>\s?/, ''));
        i += 1;
      }
      blocks.push({
        kind: 'blockquote',
        inlines: parseKbInlineTokens(quoteLines.join(' ')),
      });
      continue;
    }

    // Unordered list
    if (/^[-*+]\s+/.test(trimmed)) {
      const items: KbMarkdownInline[][] = [];
      while (i < lines.length && /^[-*+]\s+/.test((lines[i] ?? '').trim())) {
        const itemText = (lines[i] ?? '').trim().replace(/^[-*+]\s+/, '');
        items.push(parseKbInlineTokens(itemText));
        i += 1;
      }
      blocks.push({ kind: 'unordered-list', items });
      continue;
    }

    // Ordered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: KbMarkdownInline[][] = [];
      while (i < lines.length && /^\d+\.\s+/.test((lines[i] ?? '').trim())) {
        const itemText = (lines[i] ?? '').trim().replace(/^\d+\.\s+/, '');
        items.push(parseKbInlineTokens(itemText));
        i += 1;
      }
      blocks.push({ kind: 'ordered-list', items });
      continue;
    }

    // Paragraph (collect consecutive plain lines)
    const paraLines: string[] = [];
    while (i < lines.length) {
      const current = (lines[i] ?? '').trim();
      if (
        current.length === 0 ||
        current.startsWith('```') ||
        current.startsWith('>') ||
        /^(#{1,6})\s+/.test(current) ||
        /^[-*+]\s+/.test(current) ||
        /^\d+\.\s+/.test(current) ||
        /^(-{3,}|\*{3,}|_{3,})$/.test(current)
      ) {
        break;
      }
      paraLines.push(current);
      i += 1;
    }
    if (paraLines.length > 0) {
      blocks.push({
        kind: 'paragraph',
        inlines: parseKbInlineTokens(paraLines.join(' ')),
      });
    } else {
      i += 1;
    }
  }

  return blocks;
}
