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
type Group = 'blockView' | 'blockTemplate' | 'blockField' | 'blockTag';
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
}

export function $writeRecords<T>(
  node: LexicalNode,
  group: Group,
  entries: T[],
  name: (item: T) => string
) {
  const bag: Bag = {};
  entries.forEach((entry, index) => {
    const key = group + '-' + encodeURIComponent(JSON.stringify(name(entry)));
    bag[key] = JSON.stringify([index, entry]);
  });
  $replaceGroup(node, group, bag);
}

export function readRecords(bag: Bag, group: Group): unknown[] | undefined {
  const items = [];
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
  // Concurrent additions at the same index must sort identically on both peers.
  return items
    .sort((a, b) => a.index - b.index || (a.key < b.key ? -1 : 1))
    .map((item) => item.value);
}
