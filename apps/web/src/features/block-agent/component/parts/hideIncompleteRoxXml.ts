/**
 * Hide a trailing unclosed Macro mention tag so agent text does not
 * flash raw `<m-document-mention>` XML. Complete tags and code stay intact.
 */
export function hideIncompleteRoxXml(text: string): string {
  const open = text.lastIndexOf('<m-');
  if (open === -1) return text;
  if (isInCode(text, open)) return text;
  const after = text.slice(open);
  if (/^<m-[a-zA-Z0-9_-]+>[\s\S]*<\/m-[a-zA-Z0-9_-]+>/.test(after)) {
    return text;
  }
  return text.slice(0, open);
}

/**
 * Strip leaked `<think>` / `</think>` reasoning tags outside code blocks.
 * Preserves literal tags inside inline backticks and fenced code blocks.
 */
export function stripLeakedReasoningTags(
  text: string,
  options?: { inFlight?: boolean }
): string {
  if (!/<\/?think/i.test(text)) return text;

  let result = stripCompleteThinkBlocks(text);

  const lastClose = findLastMatchOutsideCode(result, /<\/think\s*>/gi);
  if (lastClose) {
    const after = result.slice(lastClose.end).replace(/^\s+/, '');
    if (after.length > 0 || options?.inFlight) {
      result = after;
    } else {
      return result.slice(0, lastClose.start).trimEnd();
    }
  }

  if (options?.inFlight) {
    const open = findLastMatchOutsideCode(result, /<think(?:\s[^>]*)?>/gi);
    if (open) {
      return result.slice(0, open.start);
    }
  }

  return result;
}

function stripCompleteThinkBlocks(text: string): string {
  let out = text;
  while (true) {
    const open = findFirstMatchOutsideCode(out, /<think(?:\s[^>]*)?>/gi);
    if (!open) break;
    const close = findFirstMatchOutsideCode(out, /<\/think\s*>/gi, open.end);
    if (!close) break;
    const before = out.slice(0, open.start);
    const after = out.slice(close.end);
    out =
      before.trim().length === 0
        ? after.replace(/^\s+/, '')
        : `${before}${after}`;
  }
  return out;
}

function findFirstMatchOutsideCode(
  text: string,
  pattern: RegExp,
  fromIndex = 0
): { start: number; end: number } | undefined {
  const re = new RegExp(pattern.source, pattern.flags);
  re.lastIndex = fromIndex;
  for (let match = re.exec(text); match !== null; match = re.exec(text)) {
    if (!isInCode(text, match.index)) {
      return { start: match.index, end: match.index + match[0].length };
    }
  }
  return undefined;
}

function findLastMatchOutsideCode(
  text: string,
  pattern: RegExp
): { start: number; end: number } | undefined {
  const re = new RegExp(pattern.source, pattern.flags);
  let last: { start: number; end: number } | undefined;
  for (let match = re.exec(text); match !== null; match = re.exec(text)) {
    if (!isInCode(text, match.index)) {
      last = { start: match.index, end: match.index + match[0].length };
    }
  }
  return last;
}

/** Follow Lexical's backtick fences, including fences still being streamed. */
function isInCode(text: string, position: number): boolean {
  let closingFence: RegExp | undefined;
  let offset = 0;
  for (const line of text.split('\n')) {
    const containsPosition = position < offset + line.length + 1;
    if (closingFence) {
      if (containsPosition) return true;
      if (closingFence.test(line.trimEnd())) closingFence = undefined;
    } else {
      const fence = /^[ \t]*(`{3,})/.exec(line);
      if (fence) {
        if (containsPosition) return true;
        const length = fence[1].length;
        const rest = line.trimEnd().slice(fence[0].length);
        if (!new RegExp(`\`{${length},}$`).test(rest)) {
          closingFence = new RegExp(`^[ \\t]*\`{${length},}$`);
        }
      } else if (containsPosition) {
        for (const span of line.matchAll(/(^|[^\\`])(`+)(.*?)\2(?!`)/g)) {
          const start = offset + span.index + span[1].length;
          const end = offset + span.index + span[0].length;
          if (position >= start && position < end) return true;
        }
        return false;
      }
    }
    offset += line.length + 1;
  }
  return false;
}
