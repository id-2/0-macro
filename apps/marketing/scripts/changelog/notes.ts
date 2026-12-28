import {
  CHANGE_AREAS,
  type ChangeArea,
  type ChangeEntry,
  type ChangeKind,
  KIND_LABELS,
} from '../../src/features/changelog/core/changelog';

export type Note = Omit<ChangeEntry, 'pull'>;

export interface PullNotes {
  notes: Note[];
  /** Lines that break the format. They are reported and never published. */
  malformed: string[];
  /** The author wrote that readers do not need to know about the change. */
  internal: boolean;
  /** Somebody read a security-related text and allowed it (notes file only). */
  reviewed: boolean;
}

const SECTION = 'Что нового';
const INTERNAL = 'нет';
const REVIEWED = 'проверено';

const KINDS = new Map<string, ChangeKind>([
  [KIND_LABELS.new, 'new'],
  [KIND_LABELS.improved, 'improved'],
  [KIND_LABELS.fixed, 'fixed'],
]);

const isArea = (name: string): name is ChangeArea =>
  CHANGE_AREAS.some((area) => area === name);

/**
 * One line of a note: `- Новое · Чат, Агенты: Заголовок. Пояснение.`
 * The text goes to a public page as plain text, so addresses and markup are
 * refused instead of being cleaned up.
 */
function parseNote(line: string): Note | undefined {
  const match = line.match(/^[-*] (\S+) · ([^:]+): (.+)$/);
  if (!match) return undefined;

  const kind = KINDS.get(match[1]);
  const areas = match[2].split(',').map((name) => name.trim());
  const body = match[3].trim();
  if (!kind || !areas.every(isArea)) return undefined;
  if (/https?:|\S@\S|[`<>[\]]|\*\*/.test(body)) return undefined;

  // The title is the first sentence. A dot inside «3.5» does not end it.
  const end = body.search(/\.(?:\s|$)/);
  const title = end === -1 ? body : body.slice(0, end);
  const text = end === -1 ? '' : body.slice(end + 1).trim();
  return { kind, areas, title, text };
}

/** Hidden text never gets out, not even when a comment is left open. */
const withoutComments = (source: string) =>
  source.replace(/\r/g, '').replace(/<!--[\s\S]*?(?:-->|$)/g, '');

function parseLines(source: string): Omit<PullNotes, 'reviewed'> {
  const lines = source
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean);
  const internal =
    lines.length === 1 &&
    lines[0].toLowerCase().replace(/^[-*] |\.$/g, '') === INTERNAL;
  if (internal) return { notes: [], malformed: [], internal };

  const notes: Note[] = [];
  const malformed: string[] = [];
  for (const line of lines) {
    const note = parseNote(line);
    if (note) notes.push(note);
    else malformed.push(line);
  }
  return { notes, malformed, internal };
}

/** The «Что нового» section of a pull request description, if it has one. */
export function parsePullBody(body: string): PullNotes | undefined {
  const lines = withoutComments(body).split('\n');
  const heading = new RegExp(`^(#+)\\s+(?:\\d+\\.\\s+)?${SECTION}\\s*$`, 'i');
  const start = lines.findIndex((line) => heading.test(line));
  if (start === -1) return undefined;

  const rest = lines.slice(start + 1);
  // A heading, a rule, or the signature a tool leaves at the end.
  const end = rest.findIndex((line) => /^#+\s|^---+\s*$|^🤖 /.test(line));
  const section = end === -1 ? rest : rest.slice(0, end);
  const parsed = parseLines(section.join('\n'));

  // The template is left as it was: the same as having no section.
  if (!parsed.internal && !parsed.notes.length && !parsed.malformed.length)
    return undefined;
  return { ...parsed, reviewed: false };
}

/**
 * The notes file: `## #70` starts the notes of a pull request, and
 * `## #70 проверено` also allows a text that the security filter holds.
 */
export function parseNotesFile(source: string): Map<number, PullNotes> {
  const byPull = new Map<number, PullNotes>();
  const [, ...sections] = withoutComments(source).split(/^## /m);

  for (const section of sections) {
    const [heading, ...lines] = section.split('\n');
    const match = heading.trim().match(/^#(\d+)(?: (\S+))?$/);
    if (!match || (match[2] && match[2] !== REVIEWED))
      throw new Error(`Unknown heading in the notes file: "${heading}"`);

    const pull = Number(match[1]);
    if (byPull.has(pull))
      throw new Error(`The notes file lists #${pull} twice`);
    byPull.set(pull, {
      ...parseLines(lines.join('\n')),
      reviewed: match[2] === REVIEWED,
    });
  }
  return byPull;
}
