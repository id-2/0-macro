/** Markdown at the edges every provider shares: composer to text, text to Markdown. */

const FENCE = /^```/;

/** Markdown inline syntax the composer writes, one alternative per group. */
const MARKDOWN_INLINE =
  /<m-link>(.*?)<\/m-link>|(`+)([^`]|[^`][\s\S]*?[^`])\2|\\([\\`*_{}[\]()#+\-.!~>|<])|\*\*((?:[^*]|\*[^*\s](?:[^*]*?[^*\s])?\*)+?)\*\*|__([\s\S]+?)__|\*([^*\s](?:[\s\S]*?[^*\s])?)\*|_([^_\s](?:[\s\S]*?[^_\s])?)_|~~([\s\S]+?)~~|\[([^\]]+)\]\(([^)\s]+)\)|<(https?:\/\/[^>\s]+)>/g;

/** What a service writes around formatted text; empty when it sends plain text. */
export type TextMarks = {
  bold: string;
  italic: string;
  strike: string;
  code: string;
  fence: string;
};

function markdownInline(text: string, marks: TextMarks): string {
  const wrap = (mark: string, inner: string) =>
    `${mark}${markdownInline(inner, marks)}${mark}`;
  return text.replace(
    MARKDOWN_INLINE,
    (
      _match,
      macroLink: string | undefined,
      _ticks: string | undefined,
      code: string | undefined,
      escaped: string | undefined,
      starBold: string | undefined,
      underscoreBold: string | undefined,
      starItalic: string | undefined,
      underscoreItalic: string | undefined,
      strike: string | undefined,
      linkText: string | undefined,
      linkUrl: string | undefined,
      autolink: string | undefined
    ) => {
      if (macroLink !== undefined) return composerLink(macroLink);
      if (code !== undefined) return `${marks.code}${code}${marks.code}`;
      if (escaped !== undefined) return escaped;
      const bold = starBold ?? underscoreBold;
      if (bold !== undefined) return wrap(marks.bold, bold);
      const italic = starItalic ?? underscoreItalic;
      if (italic !== undefined) return wrap(marks.italic, italic);
      if (strike !== undefined) return wrap(marks.strike, strike);
      if (linkText !== undefined && linkUrl !== undefined)
        return spelledLink(linkText, linkUrl, markdownInline(linkText, marks));
      return autolink ?? '';
    }
  );
}

/** A link as text: its URL alone when the text is the URL, else both. */
function spelledLink(text: string, url: string, formatted = text): string {
  if (!text) return url;
  return text === url || `https://${text}` === url
    ? text
    : `${formatted} (${url})`;
}

/**
 * The composer's `<m-link>` tag (a pasted, typed or edited link, or a URL the
 * user unlinked) as text. Its `text` is plain, not Markdown.
 */
function composerLink(json: string): string {
  let data: { url?: unknown; text?: unknown; unlinked?: unknown };
  try {
    data = JSON.parse(json);
  } catch {
    return '';
  }
  const text = typeof data.text === 'string' ? data.text : '';
  const url = typeof data.url === 'string' ? data.url : '';
  if (data.unlinked === true || !url) return text;
  return spelledLink(text, url);
}

function markdownLine(line: string, marks: TextMarks): string {
  const heading = /^#{1,6}\s+(.*)$/.exec(line);
  if (heading)
    return `${marks.bold}${markdownInline(heading[1] ?? '', marks)}${marks.bold}`;
  return markdownInline(line.replace(/^(\s*)[*+]\s+/, '$1- '), marks);
}

/** Composer Markdown as text with a service's own marks. */
export function markdownToText(markdown: string, marks: TextMarks): string {
  const out: string[] = [];
  let code: string[] | undefined;
  const fenced = (lines: string[]) =>
    `${marks.fence}${lines.join('\n')}${marks.fence}`;
  for (const line of markdown.split('\n')) {
    if (FENCE.test(line)) {
      if (code) {
        out.push(fenced(code));
        code = undefined;
      } else code = [];
      continue;
    }
    if (code) code.push(line);
    else out.push(markdownLine(line, marks));
  }
  // An unterminated fence still sends its lines as code.
  if (code) out.push(fenced(code));
  return out.join('\n').trim();
}

/** ASCII punctuation, minus the `@` that mentions are found by. */
const PUNCTUATION = /[!-/:-?[-`{-~]/g;

/**
 * Received text as literal Markdown text: every punctuation mark becomes a
 * numeric character reference, which the Markdown importer decodes back to
 * the character after it has looked for syntax. No sender-written Markdown,
 * HTML or Macro tag (`<m-user-mention>`, `[[…]]`, `$$…$$`) can take effect.
 */
export function literal(text: string): string {
  return text.replace(
    PUNCTUATION,
    (character) => `&#${character.charCodeAt(0)};`
  );
}

/** A bare URL as a Markdown link, so it renders like Chat's links (with their preview). */
export function urlLink(url: string): string {
  const href = (url.startsWith('www.') ? `https://${url}` : url)
    .replace(/\(/g, '%28')
    .replace(/\)/g, '%29');
  return `[${literal(url)}](${href})`;
}
