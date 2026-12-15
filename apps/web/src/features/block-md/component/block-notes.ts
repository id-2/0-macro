import {
  $writeBlockNote,
  blockNoteKey,
  readRecords,
} from '@core/component/LexicalMarkdown/collaboration/workspace-state';
import { $isListNode } from '@lexical/list';
import { sha256 } from '@noble/hashes/sha2';
import { bytesToHex } from '@noble/hashes/utils';
import { $getNodeByKey, $getRoot, $isElementNode } from 'lexical';
import { z } from 'zod';
import {
  $isOutlineTarget,
  $readBlockOutline,
  $unambiguousRows,
  type OutlineBlock,
} from './block-outline';

const digest = z.string().regex(/^[0-9a-f]{64}$/);
const anchor = z.strictObject({
  start: z.number().int().nonnegative(),
  tail: z.number().int().nonnegative(),
  length: z.number().int().positive(),
  hash: digest,
  repeatedIn: digest.optional(),
});
const note = z.strictObject({
  id: z.string().min(1).max(80),
  block: z.string().min(1).max(128),
  body: z.string().trim().min(1).max(2000),
  anchor: anchor.optional(),
});
export type BlockNote = z.infer<typeof note>;
export type NoteChange =
  | { row: OutlineBlock; before?: BlockNote; value: BlockNote }
  | { before: BlockNote; value?: undefined };

function fingerprint(text: string) {
  return bytesToHex(sha256(text));
}

// The note must not keep a copy of source text after it is edited or removed.
// Remember offsets from both ends so an edit on either side can shift a phrase.
export function noteAnchor(text: string, start: number, end: number) {
  const phrase = text.slice(start, end);
  if (start < 0 || end > text.length || !phrase.trim()) return;
  const repeated = text.indexOf(phrase) !== text.lastIndexOf(phrase);
  return {
    start,
    tail: text.length - end,
    length: phrase.length,
    hash: fingerprint(phrase),
    ...(repeated ? { repeatedIn: fingerprint(text) } : {}),
  };
}

export function locatePhrase(
  text: string,
  target: NonNullable<BlockNote['anchor']>
) {
  if (target.length > text.length) return;
  if (target.repeatedIn && target.repeatedIn !== fingerprint(text)) return;
  for (const start of [
    target.start,
    text.length - target.tail - target.length,
  ]) {
    if (start < 0 || start + target.length > text.length) continue;
    const phrase = text.slice(start, start + target.length);
    if (fingerprint(phrase) !== target.hash) continue;
    if (!target.repeatedIn && text.indexOf(phrase) !== text.lastIndexOf(phrase))
      return;
    return { start, phrase };
  }
}

export function $noteSource(row: OutlineBlock) {
  const node = $getNodeByKey(row.key);
  if (!row.id || !node || !$isOutlineTarget(row)) return;
  if (!$isElementNode(node)) return node.getTextContent();
  return node
    .getChildren()
    .filter((child) => !$isListNode(child))
    .map((child) => child.getTextContent())
    .join('');
}

function readNote(key: string, raw: unknown) {
  const value = readRecords({ [key]: raw }, 'blockNote')?.[0];
  const parsed = note.safeParse(value).data;
  return parsed && blockNoteKey(parsed.id) === key ? parsed : undefined;
}

// One unreadable record must not hide the rest of the document's notes.
function $readNotes() {
  const bag = $getRoot().exportJSON().$ ?? {};
  const entries: BlockNote[] = [];
  for (const key of Object.keys(bag).sort()) {
    if (!key.startsWith('blockNote-')) continue;
    const entry = readNote(key, bag[key]);
    if (entry) entries.push(entry);
  }
  return entries;
}

export function $readMarginNotes() {
  const notes = $readNotes();
  if (!notes.length) return [];
  const targets = new Map<string, OutlineBlock>();
  const order = new Map<string, number>();
  for (const row of $unambiguousRows($readBlockOutline())) {
    if (!row.id) continue;
    targets.set(row.id, row);
    order.set(row.id, order.size);
  }
  return notes
    .map((entry) => {
      const row = targets.get(entry.block);
      const source = row && entry.anchor ? $noteSource(row) : undefined;
      const phrase =
        source && entry.anchor ? locatePhrase(source, entry.anchor) : undefined;
      return { entry, row, phrase };
    })
    .sort(
      (a, b) =>
        (order.get(a.entry.block) ?? Infinity) -
          (order.get(b.entry.block) ?? Infinity) ||
        (a.phrase?.start ?? 0) - (b.phrase?.start ?? 0)
    );
}

export function $applyNote(change: NoteChange) {
  const id = change.value?.id ?? change.before?.id;
  if (!id) return false;
  const bag = $getRoot().exportJSON().$ ?? {};
  const key = blockNoteKey(id);
  // A corrupt or newer-format note cannot be replaced by a new note.
  if (change.before) {
    const current = readNote(key, bag[key]);
    if (!current || JSON.stringify(current) !== JSON.stringify(change.before))
      return false;
  } else if (Object.hasOwn(bag, key)) return false;
  if (!change.value) {
    $writeBlockNote(id, undefined);
    return true;
  }
  const { row } = change;
  const value = note.safeParse(change.value).data;
  if (
    !value ||
    value.block !== row.id ||
    (change.before && change.before.block !== row.id)
  )
    return false;
  const text = $noteSource(row);
  if (text === undefined || (value.anchor && !locatePhrase(text, value.anchor)))
    return false;
  if (
    !$unambiguousRows($readBlockOutline()).some(
      (r) => r.id === row.id && r.key === row.key
    )
  )
    return false;
  $writeBlockNote(id, value);
  return true;
}
