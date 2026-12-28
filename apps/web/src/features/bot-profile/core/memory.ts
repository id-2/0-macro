/** A line of the memory all of the owner's bots read. */
export type SharedEntry = { line: number; content: string };

/** Something this bot alone remembers. */
export type BotEntry = {
  id: string;
  content: string;
  updatedAt: string;
  /** The conversation it was written in, when known. */
  sourceSessionId?: string | null;
};

export type BotMemory = {
  /** `revision` is what an edit of any shared line must be based on. */
  shared: { revision: number; entries: SharedEntry[] };
  own: BotEntry[];
};

/** An entry is one line, so pasted line breaks become spaces. */
export function entryText(value: string): string {
  return value
    .split(/[\r\n\u2028\u2029]+/)
    .map((line) => line.trim())
    .filter(Boolean)
    .join(' ');
}
