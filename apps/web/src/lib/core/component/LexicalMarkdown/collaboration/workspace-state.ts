import {
  $getEditor,
  $getRoot,
  $setState,
  createState,
  type LexicalEditor,
  type LexicalNode,
  type StateConfig,
} from 'lexical';

// Each name gets its own scalar in the existing Loro $ map. Nested plain
// objects may otherwise be replaced when unrelated metadata is serialized.
type Group =
  | 'blockView'
  | 'blockTemplate'
  | 'blockField'
  | 'blockTag'
  | 'blockNote'
  | 'blockBoard'
  | 'blockLink';
type Bag = Record<string, unknown>;
const keys = new WeakMap<
  LexicalEditor,
  Map<string, StateConfig<string, string>>
>();

function $entry(key: string) {
  const editor = $getEditor();
  let entries = keys.get(editor);
  if (!entries) {
    entries = new Map();
    keys.set(editor, entries);
  }
  let state = entries.get(key);
  if (!state) {
    state = createState(key, {
      parse: (v) => (typeof v === 'string' ? v : ''),
    });
    entries.set(key, state);
  }
  return state;
}

function groupKeys(bag: Bag, group: Group) {
  return Object.keys(bag).filter((key) => key.startsWith(group + '-'));
}

function $replaceGroup(node: LexicalNode, group: Group, next: Bag) {
  const before: Bag = node.exportJSON().$ ?? {};
  const keys = new Set([
    ...groupKeys(before, group),
    ...groupKeys(next, group),
  ]);
  for (const key of keys) {
    if (before[key] === next[key]) continue;
    const value = next[key];
    if (typeof value === 'string' || value == null)
      $setState(node, $entry(key), value ?? '');
  }
}

// Do not reset version stamps or any other node states on the root.
export function $receiveWorkspace(next: Bag = {}) {
  $replaceGroup($getRoot(), 'blockView', next);
  $replaceGroup($getRoot(), 'blockTemplate', next);
  $replaceGroup($getRoot(), 'blockNote', next);
  $replaceGroup($getRoot(), 'blockBoard', next);
  $replaceGroup($getRoot(), 'blockLink', next);
}

// Links are a set. Adding or dropping one pair must not rewrite an index
// on any other pair while a collaborator is adding or removing links.
function linkKey(source: string, target: string) {
  return 'blockLink-' + encodeURIComponent(JSON.stringify([source, target]));
}

export function $writeBlockLink(
  source: string,
  target: string,
  linked: boolean
) {
  $setState($getRoot(), $entry(linkKey(source, target)), linked ? '1' : '');
}

export function readBlockLinks(bag: Bag) {
  const links: { source: string; target: string }[] = [];
  for (const key of groupKeys(bag, 'blockLink').sort()) {
    if (bag[key] !== '1') continue;
    try {
      const pair: unknown = JSON.parse(
        decodeURIComponent(key.slice('blockLink-'.length))
      );
      if (!Array.isArray(pair) || pair.length !== 2) continue;
      const [source, target] = pair;
      if (
        typeof source === 'string' &&
        typeof target === 'string' &&
        source &&
        target &&
        source !== target &&
        linkKey(source, target) === key
      )
        links.push({ source, target });
    } catch {
      // Ignore a malformed key without erasing this or any other link.
    }
  }
  return links;
}

// Notes are independent records, ordered by their block in the outline.
// Removing one never renumbers or overwrites a peer's edit to another.
export function blockNoteKey(name: string) {
  return 'blockNote-' + encodeURIComponent(JSON.stringify(name));
}

export function $writeBlockNote(name: string, value?: unknown) {
  const key = blockNoteKey(name);
  const next = value === undefined ? '' : JSON.stringify([0, value]);
  $setState($getRoot(), $entry(key), next);
}

// Board elements are independent records too: moving one never writes
// another, so people can arrange the same board at once.
export function boardElementKey(id: string) {
  return 'blockBoard-' + encodeURIComponent(JSON.stringify(id));
}

export function $writeBoardElement(id: string, value?: unknown) {
  const next = value === undefined ? '' : JSON.stringify([0, value]);
  $setState($getRoot(), $entry(boardElementKey(id)), next);
}

export function $writeRecords<T>(
  node: LexicalNode,
  group: Exclude<Group, 'blockNote' | 'blockBoard' | 'blockLink'>,
  entries: T[],
  name: (item: T) => string
) {
  // Position and content share one register. Keep every existing position:
  // moving an unchanged record would also publish its stale value. New keys
  // may reuse a released slot or precede the first record; otherwise append.
  // Reordering existing keys requires a separate ordering contract.
  const previous = orderedRecords(node.exportJSON().$ ?? {}, group);
  if (!previous) return;
  const positions = new Map(previous.map(({ key, index }) => [key, index]));
  const next = entries.map((value) => ({
    key: group + '-' + encodeURIComponent(JSON.stringify(name(value))),
    value,
  }));
  const names = new Set(next.map(({ key }) => key));
  // A rename replaces a key in place. Reuse its vacated position instead
  // of pushing unchanged following records (and their stale values) back.
  const available = previous.filter(({ key }) => !names.has(key));
  let last = previous.at(-1)?.index ?? -1;
  const records: { key: string; index: number; value: T }[] = [];
  for (const [offset, { key, value }] of next.entries()) {
    let index = positions.get(key);
    if (index === undefined) {
      const prior = records.at(-1);
      const following = next
        .slice(offset + 1)
        .find((entry) => positions.has(entry.key));
      const after = following && {
        key: following.key,
        index: positions.get(following.key)!,
      };
      const released = available.findIndex((slot) => {
        const candidate = { key, index: slot.index };
        return (
          (!prior || compareRecords(prior, candidate) < 0) &&
          (!after || compareRecords(candidate, after) < 0)
        );
      });
      if (released >= 0) index = available.splice(released, 1)[0].index;
      else if (!prior && after && Number.isSafeInteger(after.index - 1))
        index = after.index - 1;
      else {
        // No released slot fits here. Append the new key instead of
        // rewriting an unchanged peer's content to move it.
        last = Math.min(Number.MAX_SAFE_INTEGER, last + 1);
        index = last;
      }
    }
    records.push({ key, index, value });
  }
  const bag: Bag = {};
  // At the integer boundary, stable key order breaks ties. Never compact
  // existing records: their values may have changed on another replica.
  records.forEach(({ key, index, value }) => {
    bag[key] = JSON.stringify([index, value]);
  });
  $replaceGroup(node, group, bag);
}

type RecordOrder = { key: string; index: number };

// Concurrent additions at the same index sort identically on both peers.
function compareRecords(a: RecordOrder, b: RecordOrder) {
  if (a.index !== b.index) return a.index - b.index;
  if (a.key === b.key) return 0;
  return a.key < b.key ? -1 : 1;
}

function orderedRecords(bag: Bag, group: Exclude<Group, 'blockLink'>) {
  const items: (RecordOrder & { value: unknown })[] = [];
  for (const key of groupKeys(bag, group)) {
    const raw = bag[key];
    if (raw == null) continue;
    if (typeof raw !== 'string') return;
    try {
      const record: unknown = JSON.parse(raw);
      if (
        !Array.isArray(record) ||
        record.length !== 2 ||
        !Number.isSafeInteger(record[0])
      )
        return;
      items.push({ key, index: Number(record[0]), value: record[1] });
    } catch {
      return;
    }
  }
  return items.sort(compareRecords);
}

export function readRecords(
  bag: Bag,
  group: Exclude<Group, 'blockLink'>
): unknown[] | undefined {
  return orderedRecords(bag, group)?.map((item) => item.value);
}
