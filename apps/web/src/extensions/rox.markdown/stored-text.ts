// What the editor cannot represent of a stored Markdown file, kept as written.

/** A YAML block at the start of the file. The editor would read it as text between two rules. */
const FRONT_MATTER =
  /^---\r?\n(?=[\w-]+[ \t]*:)[\s\S]*?\r?\n---[ \t]*(?:\r?\n|$)\s*/;

export function splitStoredText(text: string) {
  const frontMatter = FRONT_MATTER.exec(text)?.[0] ?? '';
  return {
    frontMatter,
    body: text.slice(frontMatter.length),
    ending: /\r?\n$/.exec(text)?.[0] ?? '',
  };
}

/** Throws on another encoding: saving such a file would replace its characters. */
export function decodeStoredText(bytes: ArrayBuffer): string {
  return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
}
