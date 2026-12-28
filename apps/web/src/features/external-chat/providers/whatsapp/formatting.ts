/**
 * WhatsApp formats with single markers (`*bold*`, `_italic_`, `~strike~`,
 * `` `code` ``, ```` ```monospace``` ````); the composer and the message
 * renderer speak Markdown. These convert at the send and display edges.
 */

import { mentionPattern } from '../../core/mentions';
import type { Mention } from '../../core/rich';
import { literal, markdownToText, urlLink } from '../markdown';

/** WhatsApp's markers around formatted text. */
const WHATSAPP_MARKS = {
  bold: '*',
  italic: '_',
  strike: '~',
  code: '`',
  fence: '```',
};

/** Composer Markdown to the text WhatsApp sends and formats. */
export function markdownToWhatsApp(markdown: string): string {
  return markdownToText(markdown, WHATSAPP_MARKS);
}

/** WhatsApp's markers, bounded by a non-word character or the line edge. */
const WHATSAPP_INLINE =
  /(`[^`\n]+`)|((?:https?:\/\/|www\.)[^\s<>]*[^\s<>.,;:!?'")\]*_~])|(^|[^\p{L}\p{N}*_~])([*_~])(?!\s)([^\n]*?[^\s*_~]|[^\s*_~])\4(?![\p{L}\p{N}*_~])/gu;

const MARKDOWN_FOR: Record<string, string> = { '*': '**', _: '*', '~': '~~' };

/** `macro|ana@example.com` → its email; the mention chip resolves the name. */
function macroEmail(userId: string): string | undefined {
  return userId.startsWith('macro|')
    ? userId.slice('macro|'.length)
    : undefined;
}

/**
 * A mentioned person: a verified Macro user becomes Chat's mention chip,
 * anyone else their WhatsApp name or number in bold, the way WhatsApp shows
 * it. The chip's JSON escapes `<` and `>`, so a name can't close the tag.
 */
function mentionMarkdown(mention: Mention): string {
  const email = mention.userId ? macroEmail(mention.userId) : undefined;
  if (!mention.userId || !email) return `**@${literal(mention.name)}**`;
  const json = JSON.stringify({
    userId: mention.userId,
    email,
    displayName: mention.name,
  })
    .replace(/</g, '\\u003c')
    .replace(/>/g, '\\u003e');
  return `<m-user-mention>${json}</m-user-mention>`;
}

function plainText(text: string, mentions: Mention[]): string {
  const pattern = mentionPattern(mentions);
  if (!pattern) return literal(text);
  let out = '';
  let last = 0;
  for (const found of text.matchAll(pattern)) {
    const mention = mentions.find((each) => each.token === found[1]);
    if (!mention) continue;
    out += literal(text.slice(last, found.index)) + mentionMarkdown(mention);
    last = found.index + found[0].length;
  }
  return out + literal(text.slice(last));
}

/**
 * Characters a code span may hold. The importer neither decodes nor
 * transforms inside a code span, so it must hold nothing a Macro tag, link,
 * citation or equation could start with.
 */
const SAFE_CODE = /^[\p{L}\p{N}\s.,;?'"()+\-=/#%@^{}|]+$/u;

/**
 * `` `code` `` as a code span when that is safe and will form (not beside
 * another span's backtick); otherwise as literal text.
 */
function inlineCode(code: string, before: string, after: string | undefined) {
  const content = code.slice(1, -1);
  if (SAFE_CODE.test(content) && !before.endsWith('`') && after !== '`')
    return code;
  return literal(code);
}

function whatsappInline(text: string, mentions: Mention[]): string {
  let out = '';
  let last = 0;
  for (const found of text.matchAll(WHATSAPP_INLINE)) {
    const [whole, code, url, before = '', marker = '', inner = ''] = found;
    out += plainText(text.slice(last, found.index), mentions);
    last = found.index + whole.length;
    if (code !== undefined) out += inlineCode(code, out, text[last]);
    else if (url !== undefined) out += urlLink(url);
    else {
      const markdown = MARKDOWN_FOR[marker] ?? '';
      out += `${plainText(before, mentions)}${markdown}${whatsappInline(inner, mentions)}${markdown}`;
    }
  }
  return out + plainText(text.slice(last), mentions);
}

/** WhatsApp's line formats: `- ` / `* ` bullets, `1. ` numbers and `> ` quotes. */
const WHATSAPP_LINE = /^(?:([-*]) |(\d{1,9})\. |> ?)/;

function whatsappLine(line: string, mentions: Mention[]): string {
  const block = WHATSAPP_LINE.exec(line);
  if (!block) return whatsappInline(line, mentions);
  const rest = whatsappInline(line.slice(block[0].length), mentions);
  if (block[1]) return `- ${rest}`;
  if (block[2]) return `${block[2]}. ${rest}`;
  return `> ${rest}`;
}

/**
 * A received WhatsApp body as Markdown for the shared message renderer.
 * Only what this function writes is Markdown: WhatsApp's own formatting,
 * links for bare http(s) URLs, and a mention chip for each `@<token>` that
 * DSS matched to a verified Macro user. Everything else is literal text.
 */
export function whatsappToMarkdown(
  text: string,
  mentions: Mention[] = []
): string {
  return text
    .split(/(```[\s\S]*?```)/)
    .map((part) =>
      part.startsWith('```') && part.endsWith('```') && part.length >= 6
        ? `\n\`\`\`\n${part.slice(3, -3).replace(/^\n|\n$/g, '')}\n\`\`\`\n`
        : part
            .split('\n')
            .map((line) => whatsappLine(line, mentions))
            .join('\n')
    )
    .join('')
    .trim();
}
