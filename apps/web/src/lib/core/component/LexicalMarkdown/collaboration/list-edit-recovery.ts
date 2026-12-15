import {
  type ContainerID,
  type Frontiers,
  idStrToId,
  type LoroDoc,
  type LoroEventBatch,
  LoroMap,
  LoroText,
} from 'loro-crdt';
import { type DisplacedText, replayListInsertions } from './list-insertion';

export type RecoveredListEdit = { local: string; incoming: string };
export type ListEditHistory = Map<
  string,
  { id: ContainerID; version: Frontiers; inserted?: number }
>;

function stableId(node: LoroMap) {
  const state = node.get('$');
  const id = state instanceof LoroMap ? state.get('id') : undefined;
  return typeof id === 'string' && id ? id : undefined;
}

// A list move can recreate a whole subtree. Match the stable item and
// text node together, never a line number, cursor or displayed string.
function listTextKey(text: LoroText) {
  const leaf = text.parent();
  if (!(leaf instanceof LoroMap) || leaf.get('type') !== 'text') return;
  let item = leaf.parent()?.parent();
  while (item instanceof LoroMap) {
    const type = item.get('type');
    if (type !== 'link' && type !== 'autolink' && type !== 'comment-mark')
      break;
    item = item.parent()?.parent();
  }
  if (!(item instanceof LoroMap) || item.get('type') !== 'listitem') return;
  const itemId = stableId(item);
  const leafId = stableId(leaf);
  if (itemId && leafId) return JSON.stringify([itemId, leafId]);
}

type TextDeltaPart = { insert?: string; delete?: number };

function nextInsertedLength(
  initial: number | undefined,
  parts: TextDeltaPart[],
  historic: boolean
): number | undefined {
  let inserted = initial;
  // A remount can start observing inside an older Undo group. A mixed
  // reversal may restore unseen edits, so its net length proves nothing.
  if (
    historic &&
    parts.some((part) => part.insert) &&
    parts.some((part) => part.delete)
  ) {
    return undefined;
  }
  for (const part of parts) {
    if (part.delete) {
      inserted =
        historic && inserted !== undefined ? inserted - part.delete : undefined;
    }
    if (part.insert && inserted !== undefined) {
      inserted += part.insert.length;
    }
  }
  return inserted !== undefined && inserted < 0 ? undefined : inserted;
}

function isOpId(value: string): value is `${number}@${number}` {
  return /^\d+@\d+$/.test(value);
}

/** Recovery-only by default. Writable sessions may replay a proven local insertion. */
export function observeListEdits(
  doc: LoroDoc,
  onConflicts: (edits: RecoveredListEdit[]) => void,
  canReplay?: () => boolean,
  options: { history?: ListEditHistory; isCurrent?: () => boolean } = {}
) {
  // One reference per live, locally edited leaf. The pane may retain these
  // across a manager reset, but never carries text snapshots between docs.
  const edits: ListEditHistory = options.history ?? new Map();

  function pruneEdits(checkVersion = false) {
    for (const [key, prior] of edits) {
      try {
        const text = doc.getContainerById(prior.id);
        if (
          !(text instanceof LoroText) ||
          text.isDeleted() ||
          listTextKey(text) !== key
        ) {
          edits.delete(key);
          continue;
        }
        if (checkVersion) {
          const order = doc.cmpFrontiers(prior.version, doc.frontiers());
          if (order === undefined || order > 0) edits.delete(key);
        }
      } catch {
        // A replacement snapshot may omit the old container or its history.
        edits.delete(key);
      }
    }
  }
  pruneEdits(true);

  function rememberLocalEdits(batch: LoroEventBatch) {
    // A replay is still this writer's text. Track its new container if a
    // peer moves the item again before receiving the recovered insertion.
    const authored =
      batch.origin === 'to-loro' || batch.origin === 'list-insertion';
    // Loro uses this origin for both Undo and Redo.
    const historic = batch.origin === 'undo';
    for (const event of batch.events) {
      if (
        event.diff.type !== 'text' ||
        !event.diff.diff.some((part) => part.insert || part.delete)
      )
        continue;
      const text = doc.getContainerById(event.target);
      if (!(text instanceof LoroText)) continue;
      const key = listTextKey(text);
      if (!key) continue;
      const prior = edits.get(key);
      if (!authored && !historic) {
        // An untracked local edit can also be undone; its deletion must
        // never cancel the accounting for an earlier authored insertion.
        if (prior) {
          prior.id = event.target;
          prior.version = batch.to;
          prior.inserted = undefined;
        }
        continue;
      }
      // Count only a known history of our own insertions, in the UTF-16
      // units used by Loro events. Remote insertions never enter this count.
      // Mixed edits remain a conservative copy instead of guessing ownership.
      const inserted = nextInsertedLength(
        prior?.id === event.target ? prior.inserted : 0,
        event.diff.diff,
        historic
      );
      if (inserted === 0) {
        edits.delete(key);
        continue;
      }
      edits.set(key, { id: event.target, version: batch.to, inserted });
    }
  }

  function findReplacements(batch: LoroEventBatch) {
    // Reparenting creates a new text container. Its map assignment is
    // present even if the new text is empty and emits no text event.
    const replacements = new Map<string, LoroText | undefined>();
    for (const { diff } of batch.events) {
      if (diff.type !== 'map') continue;
      const text = diff.updated.text;
      if (!(text instanceof LoroText) || text.isDeleted()) continue;
      const key = listTextKey(text);
      if (!key || !edits.has(key)) continue;
      // Do not guess which copy to compare when IDs are ambiguous.
      replacements.set(key, replacements.has(key) ? undefined : text);
    }
    return replacements;
  }

  let disposed = false;
  let generation = 0;
  const stop = doc.subscribe((batch) => {
    if (disposed || options.isCurrent?.() === false) return;
    if (batch.by === 'checkout') {
      generation++;
      edits.clear();
      return;
    }
    const structural = batch.events.some((event) => event.diff.type === 'list');
    if (batch.by === 'local') {
      rememberLocalEdits(batch);
      if (structural) pruneEdits();
      return;
    }
    if (!edits.size || !structural) return;

    const replacements = findReplacements(batch);
    const conflicts: DisplacedText[] = [];
    for (const [key, next] of replacements) {
      const prior = edits.get(key);
      if (!prior) continue;
      const old = doc.getContainerById(prior.id);
      if (!(old instanceof LoroText) || !old.isDeleted()) continue;
      edits.delete(key);
      if (!next) continue;
      // A nested container ID encodes the operation that created it.
      // Only incomparable frontiers establish a concurrent replacement.
      const op = next.id.split(':')[1];
      if (
        !isOpId(op) ||
        doc.cmpFrontiers(prior.version, [idStrToId(op)]) !== undefined
      )
        continue;
      const local = old.toString();
      const incoming = next.toString();
      if (local && local !== incoming)
        conflicts.push({ local, incoming, old, next });
    }
    pruneEdits();
    if (!conflicts.length) return;
    function notify(entries: DisplacedText[]) {
      if (entries.length)
        onConflicts(
          entries.map(({ local, incoming }) => ({ local, incoming }))
        );
    }
    if (!canReplay) return notify(conflicts);
    // Import callbacks cannot mutate Loro. Recheck the session and frontier
    // after leaving the transaction and before inserting anything.
    const observedGeneration = generation;
    queueMicrotask(() => {
      if (
        disposed ||
        generation !== observedGeneration ||
        options.isCurrent?.() === false
      )
        return;
      let pending = conflicts;
      try {
        if (canReplay())
          pending = replayListInsertions(doc, batch.from, batch.to, conflicts);
      } catch {
        // A shallow snapshot can omit the operations needed for proof.
      }
      notify(pending);
    });
  });

  return () => {
    disposed = true;
    stop();
  };
}
