import { t } from '@app/lib/i18n';
import type { EmailContact, EmailMessage } from './email-message';

const MAX_KB_FILENAME_STEM = 120;

export type EmailKbMessageInput = Pick<
  EmailMessage,
  | 'db_id'
  | 'subject'
  | 'from'
  | 'to'
  | 'cc'
  | 'sent_at'
  | 'internal_date_ts'
  | 'created_at'
  | 'is_draft'
  | 'operation'
  | 'body_rox'
  | 'body_text'
  | 'body_replyless'
  | 'body_html_sanitized'
  | 'snippet'
>;

export interface EmailKbRecordPayload {
  title: string;
  fileName: string;
  fileType: 'md';
  content: string;
  subject: string;
  from?: string;
  to?: string;
  captureSource: 'mail_forward';
  tags: string[];
}

export function formatEmailContactForKb(
  contact: EmailContact | null | undefined
): string {
  if (!contact) return '';
  const email = contact.email.trim();
  const name = contact.name?.trim() ?? '';
  if (name && email && name.toLowerCase() !== email.toLowerCase()) {
    return `${name} <${email}>`;
  }
  return email || name;
}

function formatContactList(contacts: readonly EmailContact[]): string {
  return contacts
    .map((contact) => formatEmailContactForKb(contact))
    .filter((entry) => entry.length > 0)
    .join(', ');
}

function resolveMessageDate(
  message: Pick<
    EmailKbMessageInput,
    'sent_at' | 'internal_date_ts' | 'created_at'
  >
): string {
  return (
    message.sent_at?.trim() ||
    message.internal_date_ts?.trim() ||
    message.created_at.trim()
  );
}

function sanitizeKbMarkdownFilename(subject: string): string {
  const stem = subject
    // biome-ignore lint/suspicious/noControlCharactersInRegex: filenames must exclude ASCII control characters
    .replace(/[\u0000-\u001f\u007f/\\:*?"<>|]/g, ' ')
    .split(/\s+/)
    .filter(Boolean)
    .join(' ')
    .slice(0, MAX_KB_FILENAME_STEM)
    .trim()
    .replace(/^\.+|\.+$/g, '');
  return `${stem || 'email'}.md`;
}

function decodeHtmlEntities(input: string): string {
  return input.replace(/&(#x[0-9a-f]+|#[0-9]+|[a-z]+);/gi, (full, entity) => {
    const lower = String(entity).toLowerCase();
    if (lower === 'amp') return '&';
    if (lower === 'lt') return '<';
    if (lower === 'gt') return '>';
    if (lower === 'quot') return '"';
    if (lower === 'apos' || lower === '#39') return "'";
    if (lower === 'nbsp') return ' ';
    if (lower.startsWith('#x')) {
      const code = Number.parseInt(lower.slice(2), 16);
      return Number.isNaN(code) ? full : String.fromCodePoint(code);
    }
    if (lower.startsWith('#')) {
      const code = Number.parseInt(lower.slice(1), 10);
      return Number.isNaN(code) ? full : String.fromCodePoint(code);
    }
    return full;
  });
}

function convertSanitizedHtmlToMarkdown(html: string): string {
  const withoutScripts = html
    .replace(/<script[\s\S]*?<\/script>/gi, '')
    .replace(/<style[\s\S]*?<\/style>/gi, '');

  const withLinksAndBlocks = withoutScripts
    .replace(
      /<a\b[^>]*href=["']([^"']+)["'][^>]*>([\s\S]*?)<\/a>/gi,
      (_match, href: string, inner: string) => {
        const cleanHref = href.trim();
        const label = decodeHtmlEntities(inner.replace(/<[^>]+>/g, '')).trim();
        if (!cleanHref || cleanHref.toLowerCase().startsWith('javascript:')) {
          return label;
        }
        return label ? `[${label}](${cleanHref})` : cleanHref;
      }
    )
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/<\/(p|div|section|article|blockquote|tr|h[1-6])>/gi, '\n\n')
    .replace(/<li\b[^>]*>/gi, '- ')
    .replace(/<\/li>/gi, '\n')
    .replace(/<[^>]+>/g, '');

  return normalizeMarkdownLines(decodeHtmlEntities(withLinksAndBlocks));
}

function normalizeMarkdownLines(raw: string): string {
  const unix = raw.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  const out: string[] = [];
  let blankRun = 0;
  for (const line of unix.split('\n')) {
    const trimmedEnd = line.trimEnd();
    if (trimmedEnd.trim().length === 0) {
      blankRun += 1;
      if (blankRun <= 1) {
        out.push('');
      }
    } else {
      blankRun = 0;
      out.push(trimmedEnd);
    }
  }
  return out.join('\n').trim();
}

/** Extract clean plain/Markdown body text from an email message. */
export function extractEmailBodyMarkdown(
  message: Pick<
    EmailKbMessageInput,
    | 'body_rox'
    | 'body_text'
    | 'body_replyless'
    | 'body_html_sanitized'
    | 'snippet'
  >
): string {
  for (const candidate of [
    message.body_rox,
    message.body_text,
    message.body_replyless,
  ]) {
    const cleaned = candidate ? normalizeMarkdownLines(candidate) : '';
    if (cleaned.length > 0) {
      return cleaned;
    }
  }
  if (message.body_html_sanitized?.trim()) {
    const converted = convertSanitizedHtmlToMarkdown(
      message.body_html_sanitized
    );
    if (converted.length > 0) {
      return converted;
    }
  }
  return message.snippet ? normalizeMarkdownLines(message.snippet) : '';
}

function renderMessageHeaderBlock(message: EmailKbMessageInput): string {
  const lines: string[] = [];
  const from = formatEmailContactForKb(message.from);
  const to = formatContactList(message.to);
  const cc = formatContactList(message.cc);
  const date = resolveMessageDate(message);

  if (from) lines.push(`- **From:** ${from}`);
  if (to) lines.push(`- **To:** ${to}`);
  if (cc) lines.push(`- **Cc:** ${cc}`);
  if (date) lines.push(`- **Date:** ${date}`);

  return lines.join('\n');
}

function resolveSubject(
  primary: string | null | undefined,
  fallback?: string
): string {
  const candidate = primary?.trim() || fallback?.trim() || '';
  return candidate.length > 0 ? candidate : t('emailMessage.untitledEmail');
}

/** Build a Universal Inbox KB record creation payload for a single email message. */
export function buildEmailMessageKbPayload(
  message: EmailKbMessageInput,
  fallbackSubject?: string
): EmailKbRecordPayload {
  const subject = resolveSubject(message.subject, fallbackSubject);
  const headerBlock = renderMessageHeaderBlock(message);
  const body = extractEmailBodyMarkdown(message);
  const sections = [`# ${subject}`];
  if (headerBlock) {
    sections.push(headerBlock);
  }
  if (body) {
    sections.push(`---\n\n${body}`);
  }

  const from = formatEmailContactForKb(message.from) || undefined;
  const to = formatContactList(message.to) || undefined;

  return {
    title: subject,
    fileName: sanitizeKbMarkdownFilename(subject),
    fileType: 'md',
    content: sections.join('\n\n'),
    subject,
    from,
    to,
    captureSource: 'mail_forward',
    tags: ['email'],
  };
}

/** Filter and chronologically order non-deleted, non-draft messages in a thread for KB capture. */
export function selectSavableThreadMessages<T extends EmailKbMessageInput>(
  messages: readonly T[]
): T[] {
  const active = messages.filter(
    (msg) => msg.operation?.state !== 'DELETED' && !msg.is_draft
  );
  return [...active].sort((a, b) => {
    const timeA = Date.parse(resolveMessageDate(a));
    const timeB = Date.parse(resolveMessageDate(b));
    const delta =
      (Number.isNaN(timeA) ? 0 : timeA) - (Number.isNaN(timeB) ? 0 : timeB);
    if (delta !== 0) return delta;
    return a.db_id < b.db_id ? -1 : a.db_id > b.db_id ? 1 : 0;
  });
}

/** Build a Universal Inbox KB record creation payload for an email thread. */
export function buildEmailThreadKbPayload(params: {
  fallbackSubject: string;
  messages: readonly EmailKbMessageInput[];
}): EmailKbRecordPayload | null {
  const ordered = selectSavableThreadMessages(params.messages);
  if (ordered.length === 0) {
    return null;
  }
  const first = ordered[0]!;
  if (ordered.length === 1) {
    return buildEmailMessageKbPayload(first, params.fallbackSubject);
  }

  const latest = ordered[ordered.length - 1]!;
  const subject = resolveSubject(
    first.subject ?? latest.subject,
    params.fallbackSubject
  );

  const renderedMessages = ordered.map((msg) => {
    const header = renderMessageHeaderBlock(msg);
    const body = extractEmailBodyMarkdown(msg);
    return [header, body].filter((part) => part.length > 0).join('\n\n');
  });

  const content = `# ${subject}\n\n${renderedMessages.join('\n\n---\n\n')}`;
  const from = formatEmailContactForKb(latest.from) || undefined;
  const to = formatContactList(latest.to) || undefined;

  return {
    title: subject,
    fileName: sanitizeKbMarkdownFilename(subject),
    fileType: 'md',
    content,
    subject,
    from,
    to,
    captureSource: 'mail_forward',
    tags: ['email'],
  };
}

/** Execute a KB capture save with explicit collaborator callbacks for toast notifications. */
export async function saveEmailPayloadToKb<TRecord>(
  payload: EmailKbRecordPayload | null,
  deps: {
    createRecord: (payload: EmailKbRecordPayload) => Promise<TRecord>;
    onSuccess: (record: TRecord) => void;
    onFailure: (error: unknown) => void;
  }
): Promise<TRecord | null> {
  if (!payload) {
    return null;
  }
  try {
    const created = await deps.createRecord(payload);
    deps.onSuccess(created);
    return created;
  } catch (error) {
    deps.onFailure(error);
    return null;
  }
}
