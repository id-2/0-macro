import { deepEqual } from '@loro-mirror/core';
import {
  type ContainerID,
  type Frontiers,
  type IdSpan,
  type JsonOp,
  type LoroDoc,
  LoroMap,
  LoroMovableList,
  type LoroText,
} from 'loro-crdt';

type Session = { readonly doc: LoroDoc };

// The document pane can outlive its editor. Only a mounted, running provider
// can publish an insertion through the engine's local-update + WAL subscription.
const writers = new WeakMap<Session, () => boolean>();

export function registerListWriter(owner: Session, ready: () => boolean) {
  writers.set(owner, ready);
  return () => {
    if (writers.get(owner) === ready) writers.delete(owner);
  };
}

export function hasListWriter(owner: Session) {
  return writers.get(owner)?.() === true;
}

type StoredNode = {
  $?: { id?: string };
  children?: StoredNode[];
  text?: string;
};

// Check both sides of the move. Older documents can contain two physical
// nodes sharing one logical ID. A changed subtree alone cannot rule that out.
function uniqueNodes(doc: LoroDoc) {
  const root: StoredNode = doc.getMap('root').toJSON();
  const unique = new Map<string, StoredNode | undefined>();
  const stack = [root];
  while (stack.length) {
    const node = stack.pop();
    const id = node?.$?.id;
    if (id) unique.set(id, unique.has(id) ? undefined : node);
    if (Array.isArray(node?.children)) {
      for (const child of node.children) stack.push(child);
    }
  }
  return unique;
}

function textOperations(doc: LoroDoc, span: IdSpan) {
  const changes = new Map<ContainerID, JsonOp['content'][]>();
  for (const change of doc.exportJsonInIdSpan(span)) {
    for (const { container, content } of change.ops) {
      if (!container.endsWith(':Text')) continue;
      const ops = changes.get(container) ?? [];
      ops.push(content);
      changes.set(container, ops);
    }
  }
  return changes;
}

function singleInsertion(ops?: JsonOp['content'][]) {
  if (!ops || ops.length !== 1) return;
  const op = ops[0];
  if (op.type === 'insert' && 'text' in op && op.text) return op;
}

function listItemText(text: LoroText) {
  const leaf = text.parent();
  let item = leaf?.parent()?.parent();
  const wrappers: string[] = [];
  while (item instanceof LoroMap) {
    const type = item.get('type');
    if (type !== 'link' && type !== 'autolink' && type !== 'comment-mark')
      break;
    const data = item.get('$');
    const id = data instanceof LoroMap ? data.get('id') : undefined;
    if (typeof id !== 'string' || !id) return;
    wrappers.push(id);
    item = item.parent()?.parent();
  }
  if (!(leaf instanceof LoroMap) || !(item instanceof LoroMap)) return;
  if (item.get('type') !== 'listitem') return;
  const list = item.parent();
  if (!(list instanceof LoroMovableList)) return;
  const itemData = item.get('$');
  const leafData = leaf.get('$');
  if (!(itemData instanceof LoroMap) || !(leafData instanceof LoroMap)) return;
  const itemId = itemData.get('id');
  const leafId = leafData.get('id');
  if (typeof itemId !== 'string' || typeof leafId !== 'string') return;
  return { itemId, leafId, leaf, listId: list.id, wrappers };
}

export type DisplacedText = {
  old: LoroText;
  next: LoroText;
  local: string;
  incoming: string;
};

type ReplayWindow = {
  before: ReturnType<typeof uniqueNodes>;
  after: ReturnType<typeof uniqueNodes>;
  source: ReturnType<typeof textOperations>;
  target: ReturnType<typeof textOperations>;
};

// The import must come from one mover. The divergent history must contain
// only that move and this editor's local operations. Never replay another
// author's text. Bound the work on long offline catch-up imports.
function replayWindow(doc: LoroDoc, from: Frontiers, to: Frontiers) {
  const { forward } = doc.findIdSpansBetween(from, to);
  if (forward.length !== 1) return;
  const move = forward[0];
  if (move.peer === doc.peerIdStr || move.length > 32768) return;
  const concurrent = doc.findIdSpansBetween([move], from).forward;
  if (concurrent.length !== 1) return;
  const edit = concurrent[0];
  if (edit.peer !== doc.peerIdStr || edit.length > 32768) return;
  // The sync service sends shallow snapshots, and forkAt() throws on those.
  const prior = doc.fork();
  try {
    prior.checkout(from);
    return {
      before: uniqueNodes(prior),
      after: uniqueNodes(doc),
      source: textOperations(doc, edit),
      target: textOperations(doc, move),
    };
  } finally {
    prior.free();
  }
}

function formatsMatch(
  original: NonNullable<ReturnType<typeof listItemText>>,
  moved: NonNullable<ReturnType<typeof listItemText>>
) {
  return ['format', 'style', 'mode', 'detail'].every(
    (key) => original.leaf.get(key) === moved.leaf.get(key)
  );
}

function wrappersUnchanged(
  history: ReplayWindow,
  original: NonNullable<ReturnType<typeof listItemText>>,
  moved: NonNullable<ReturnType<typeof listItemText>>
) {
  if (!deepEqual(original.wrappers, moved.wrappers)) return false;
  for (const id of original.wrappers) {
    const before = history.before.get(id);
    const after = history.after.get(id);
    if (!before || !after) return false;
    // A moved label must keep its link/comment meaning. Use the snapshots
    // before and after import: the move can also mutate the old wrapper.
    const { children: _oldChildren, ...oldWrapper } = before;
    const { children: _newChildren, ...newWrapper } = after;
    if (!deepEqual(oldWrapper, newWrapper)) return false;
  }
  return true;
}

function eligiblePair(history: ReplayWindow, entry: DisplacedText) {
  const { old, next, incoming, local } = entry;
  const original = listItemText(old);
  const moved = listItemText(next);
  if (!original || !moved || next.isDeleted() || !old.isDeleted()) return;
  if (
    original.listId === moved.listId ||
    original.itemId !== moved.itemId ||
    original.leafId !== moved.leafId ||
    !history.before.get(original.itemId) ||
    !history.after.get(moved.itemId) ||
    history.before.get(original.leafId)?.text !== local ||
    history.after.get(moved.leafId)?.text !== incoming ||
    history.target.has(old.id)
  )
    return;
  if (!formatsMatch(original, moved)) return;
  return wrappersUnchanged(history, original, moved) || undefined;
}

function insertion(history: ReplayWindow, entry: DisplacedText) {
  if (!eligiblePair(history, entry)) return;
  const { old, next, incoming, local } = entry;
  const seed = singleInsertion(history.target.get(next.id));
  const addition = singleInsertion(history.source.get(old.id));
  if (seed?.pos !== 0 || seed.text !== incoming || !addition) return;
  // JSON operations use Unicode scalar positions. LoroText.insert on the
  // web uses UTF-16, so count surrogate pairs only once in the wire offset.
  const chars = Array.from(incoming);
  if (addition.pos < 0 || addition.pos > chars.length) return;
  const prefix = chars.slice(0, addition.pos).join('');
  if (prefix + addition.text + incoming.slice(prefix.length) !== local) return;
  return { text: next, offset: prefix.length, value: addition.text };
}

/** Returns the entries that still need a manual choice. */
export function replayListInsertions(
  doc: LoroDoc,
  from: Frontiers,
  to: Frontiers,
  entries: DisplacedText[]
) {
  if (
    doc.isDetached() ||
    doc.getPendingTxnLength() ||
    doc.cmpFrontiers(to, doc.frontiers()) !== 0
  )
    return entries;
  const history = replayWindow(doc, from, to);
  if (!history) return entries;
  const unresolved: DisplacedText[] = [];
  const edits = [];
  for (const entry of entries) {
    const edit = insertion(history, entry);
    if (!edit) unresolved.push(entry);
    else edits.push(edit);
  }
  for (const edit of edits) edit.text.insert(edit.offset, edit.value);
  if (edits.length) {
    doc.commit({ origin: 'list-insertion' });
  }
  return unresolved;
}
