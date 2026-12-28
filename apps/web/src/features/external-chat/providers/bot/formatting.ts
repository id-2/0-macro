import { literal, markdownToText, urlLink } from '../markdown';

const URL_IN_TEXT = /(?:https?:\/\/|www\.)[^\s<>]*[^\s<>.,;:!?'")\]*_~]/g;

/** Composer Markdown as the plain text a bot sends. */
export function markdownToPlain(markdown: string): string {
  return markdownToText(markdown, {
    bold: '',
    italic: '',
    strike: '',
    code: '',
    fence: '',
  });
}

/** A bot's received text as Markdown: literal, with its links clickable. */
export function plainToMarkdown(text: string): string {
  let out = '';
  let last = 0;
  for (const found of text.matchAll(URL_IN_TEXT)) {
    out += literal(text.slice(last, found.index)) + urlLink(found[0]);
    last = found.index + found[0].length;
  }
  return (out + literal(text.slice(last))).trim();
}
