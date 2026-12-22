import {
  $createListItemNode,
  $createListNode,
  $isListItemNode,
  $isListNode,
  type ListNode,
} from '@lexical/list';
import {
  createLoroDoc,
  LoroManager,
} from '@rox-one/collaboration/collab/manager';
import type { LiveSyncSource } from '@rox-one/collaboration/collab/source';
import {
  $getId,
  $setId,
  type NodeIdMappings,
  NodeReplacements,
  nodeIdPlugin,
  SupportedNodeTypes,
} from '@rox-one/lexical-core';
import { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { markdownToLoroSnapshot } from '@rox-one/lexical-core/markdown-loro-snapshot';
import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  $isElementNode,
  createEditor,
  type LexicalEditor,
  type LexicalNode,
  type ParagraphNode,
} from 'lexical';
import { okAsync } from 'neverthrow';
import { describe, expect, it, vi } from 'vitest';
import {
  $restoreBlock,
  $takeBlock,
  appendBlockToDocument,
  type TakenBlock,
} from './block-move';

function markdownEditor() {
  const editor = createEditor({
    nodes: [...SupportedNodeTypes, ...NodeReplacements],
    onError: (error) => {
      throw error;
    },
  });
  const mappings: NodeIdMappings = {
    idToNodeKeyMap: new Map(),
    nodeKeyToIdMap: new Map(),
  };
  nodeIdPlugin({ nodes: SupportedNodeTypes, mappings })(editor);
  return editor;
}

function withId<T extends LexicalNode>(node: T, id: string) {
  $setId(node, id);
  return node;
}

function item(id: string, text: string) {
  return withId($createListItemNode(), id).append($createTextNode(text));
}

/** Ids of the list items under `node`, in document order. */
function $itemIds(node: LexicalNode): (string | null)[] {
  if (!$isElementNode(node)) return [];
  return node.getChildren().flatMap((child) => [
    // A nesting wrapper holds only a list; it is not an item of its own.
    ...($isListItemNode(child) && !$isListNode(child.getFirstChild())
      ? [$getId(child)]
      : []),
    ...$itemIds(child),
  ]);
}

/** A target document's snapshot, holding a paragraph with `id` and `text`. */
async function targetSnapshot(id: string, text = 'Taken') {
  const seed = await markdownToLoroSnapshot('Existing');
  if (!seed) throw new Error('Missing snapshot');
  const manager: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'target',
  });
  await manager.initializeFromSnapshot(seed);
  const editor = markdownEditor();
  editor.update(
    () =>
      $getRoot().append(
        withId($createParagraphNode(), id).append($createTextNode(text))
      ),
    { discrete: true }
  );
  await manager.syncToLoro({ ...editor.getEditorState().toJSON() });
  const snapshot = manager.doc.export({ mode: 'snapshot' });
  manager.dispose();
  return snapshot;
}

/** Push into a fake target; returns where the block landed and the merged blocks. */
async function append(snapshot: Uint8Array, taken: TakenBlock, acked = true) {
  const pushed: Uint8Array[] = [];
  const pushUpdate = vi.fn(async (updates: Uint8Array[]) => {
    pushed.push(...updates);
    return acked;
  });
  const source = {
    documentId: 'target',
    pushUpdate,
  } as unknown as LiveSyncSource;
  const placed = await appendBlockToDocument(
    {
      source,
      doInitialSync: () => okAsync({ snapshot, awareness: new Uint8Array() }),
    },
    taken.block
  );
  const doc = createLoroDoc();
  doc.import(snapshot);
  for (const update of pushed) doc.import(update);
  const merged: LoroManager = new LoroManager(MARKDOWN_LORO_SCHEMA, {
    documentId: 'target',
  });
  const after = doc.export({ mode: 'snapshot' });
  await merged.initializeFromSnapshot(after);
  doc.free();
  const editor = markdownEditor();
  editor.setEditorState(
    editor.parseEditorState(JSON.stringify(merged.state!.state))
  );
  merged.dispose();
  return { placed, blocks: blocksOf(editor), pushUpdate, after };
}

/** Each top-level block: a list's item ids, or a block's id and text. */
function blocksOf(editor: LexicalEditor) {
  return editor.getEditorState().read(() =>
    $getRoot()
      .getChildren()
      .map((node) =>
        $isListNode(node)
          ? $itemIds(node)
          : [$getId(node), node.getTextContent()]
      )
  );
}

function sourceWith(...blocks: (() => LexicalNode)[]) {
  const editor = markdownEditor();
  editor.update(() => $getRoot().append(...blocks.map((block) => block())), {
    discrete: true,
  });
  return editor;
}

const nestedList = () =>
  $createListNode('bullet').append(
    item('first', 'First'),
    item('moved', 'Moved'),
    $createListItemNode().append(
      $createListNode('bullet').append(item('child', 'Child'))
    ),
    item('after', 'After')
  );

const paragraph = (id: string, text: string) => () =>
  withId($createParagraphNode(), id).append($createTextNode(text));

function take(editor: LexicalEditor, find: () => LexicalNode) {
  let taken: TakenBlock | undefined;
  editor.update(
    () => {
      taken = $takeBlock(find().getKey());
    },
    { discrete: true }
  );
  if (!taken) throw new Error('Nothing taken');
  return taken;
}

const secondItem = () => {
  const list = $getRoot().getFirstChildOrThrow();
  if (!$isListNode(list)) throw new Error('Expected a list');
  return list.getChildren()[1]!;
};

describe('$takeBlock and $restoreBlock', () => {
  it('takes a list item with its nested items and puts them back in place', () => {
    const source = sourceWith(nestedList);

    const taken = take(source, secondItem);
    expect(taken.nodeId).toBe('moved');
    expect(blocksOf(source)).toEqual([['first', 'after']]);

    source.update(() => $restoreBlock(taken), { discrete: true });
    expect(blocksOf(source)).toEqual([['first', 'moved', 'child', 'after']]);
  });

  it('puts back a list it emptied, between the same blocks', () => {
    const source = sourceWith(
      paragraph('a', 'A'),
      () => $createListNode('number').append(item('only', 'Only')),
      paragraph('b', 'B')
    );

    const taken = take(source, () =>
      ($getRoot().getChildAtIndex(1) as ListNode).getFirstChildOrThrow()
    );
    expect(blocksOf(source)).toEqual([
      ['a', 'A'],
      ['b', 'B'],
    ]);

    source.update(() => $restoreBlock(taken), { discrete: true });
    expect(blocksOf(source)).toEqual([['a', 'A'], ['only'], ['b', 'B']]);
  });
});

describe('$takeBlock after nested items', () => {
  it('leaves the previous item its own nested items', () => {
    const source = sourceWith(() =>
      $createListNode('bullet').append(
        item('first', 'First'),
        $createListItemNode().append(
          $createListNode('bullet').append(item('under', 'Under first'))
        ),
        item('moved', 'Moved'),
        $createListItemNode().append(
          $createListNode('bullet').append(item('child', 'Child'))
        )
      )
    );

    take(
      source,
      () => ($getRoot().getFirstChildOrThrow() as ListNode).getChildren()[2]!
    );

    expect(blocksOf(source)).toEqual([['first', 'under']]);
  });

  it('splits a list that merged where the block was, to put it back', () => {
    const source = sourceWith(
      () => $createListNode('bullet').append(item('a', 'A')),
      paragraph('p', 'Between'),
      () => $createListNode('bullet').append(item('b', 'B'))
    );
    const taken = take(source, () => $getRoot().getChildAtIndex(1)!);
    // Lists of one type that end up side by side merge.
    expect(blocksOf(source)).toEqual([['a', 'b']]);

    source.update(() => $restoreBlock(taken), { discrete: true });

    expect(blocksOf(source)).toEqual([['a'], ['p', 'Between'], ['b']]);
  });

  it('keeps the numbering of the list it splits again', () => {
    const source = sourceWith(
      () => $createListNode('number').append(item('a', 'A')),
      paragraph('p', 'Between'),
      () => $createListNode('number', 9).append(item('b', 'B'))
    );
    const taken = take(source, () => $getRoot().getChildAtIndex(1)!);

    source.update(() => $restoreBlock(taken), { discrete: true });

    expect(
      source
        .getEditorState()
        .read(() => ($getRoot().getLastChildOrThrow() as ListNode).getStart())
    ).toBe(9);
  });

  it('puts items back after the item before them when the one after is gone', () => {
    const source = sourceWith(() =>
      $createListNode('bullet').append(
        item('a', 'A'),
        item('b', 'B'),
        item('c', 'C'),
        item('d', 'D')
      )
    );
    const taken = take(source, secondItem);
    source.update(
      () =>
        $getRoot().getFirstChildOrThrow<ListNode>().getChildren()[1]!.remove(),
      {
        discrete: true,
      }
    );

    source.update(() => $restoreBlock(taken), { discrete: true });

    expect(blocksOf(source)).toEqual([['a', 'b', 'd']]);
  });
});

describe('appendBlockToDocument', () => {
  it('appends a list item with its nested items, keeping their ids', async () => {
    const taken = take(sourceWith(nestedList), secondItem);

    const { placed, blocks } = await append(await targetSnapshot('p1'), taken);

    expect(placed?.nodeId).toBe('moved');
    expect(placed?.itemIds.get('moved')).toBe('moved');
    expect(placed?.itemIds.get('child')).toBe('child');
    expect(blocks.at(-2)).toEqual(['p1', 'Taken']);
    expect(blocks.at(-1)).toEqual(['moved', 'child']);
  });

  it('gives the block a new id when the target already holds its id', async () => {
    const taken = take(sourceWith(paragraph('p1', 'Moved')), () =>
      $getRoot().getFirstChildOrThrow()
    );

    const { placed, blocks } = await append(await targetSnapshot('p1'), taken);

    expect(placed?.nodeId).toBeTruthy();
    expect(placed?.nodeId).not.toBe('p1');
    expect(blocks.slice(-2)).toEqual([
      ['p1', 'Taken'],
      [placed?.nodeId, 'Moved'],
    ]);
  });

  it('does not place a block again that an unacknowledged attempt placed', async () => {
    const taken = take(sourceWith(paragraph('p2', 'Moved')), () =>
      $getRoot().getFirstChildOrThrow()
    );

    // The first attempt lands, but its acknowledgement is lost.
    const first = await append(await targetSnapshot('p1'), taken, false);
    expect(first.placed).toBeUndefined();

    const { placed, blocks, pushUpdate } = await append(first.after, taken);

    expect(placed?.nodeId).toBe('p2');
    expect(pushUpdate).not.toHaveBeenCalled();
    expect(blocks.filter(([id]) => id === 'p2')).toHaveLength(1);
  });

  it('places a block again when the copy there differs from it', async () => {
    const source = sourceWith(paragraph('p2', 'Moved'));
    const taken = take(source, () => $getRoot().getFirstChildOrThrow());
    const first = await append(await targetSnapshot('p1'), taken, false);
    // Edited after the lost attempt came back.
    source.update(
      () => {
        $restoreBlock(taken);
        $getRoot()
          .getFirstChildOrThrow<ParagraphNode>()
          .append($createTextNode('!'));
      },
      { discrete: true }
    );
    const edited = take(source, () => $getRoot().getFirstChildOrThrow());

    const { placed, blocks } = await append(first.after, edited);

    expect(placed?.nodeId).not.toBe('p2');
    expect(blocks.slice(-2)).toEqual([
      ['p2', 'Moved'],
      [placed?.nodeId, 'Moved!'],
    ]);
  });

  it('appends to a document that has no blocks yet', async () => {
    const taken = take(sourceWith(paragraph('p3', 'Moved')), () =>
      $getRoot().getFirstChildOrThrow()
    );
    const empty = createLoroDoc();
    const snapshot = empty.export({ mode: 'snapshot' });
    empty.free();

    const { placed, blocks } = await append(snapshot, taken);

    expect(placed?.nodeId).toBe('p3');
    expect(blocks.at(-1)).toEqual(['p3', 'Moved']);
  });

  it('reports nothing placed when sync does not accept the block', async () => {
    const taken = take(sourceWith(paragraph('p4', 'Moved')), () =>
      $getRoot().getFirstChildOrThrow()
    );

    const { placed } = await append(await targetSnapshot('p1'), taken, false);

    expect(placed).toBeUndefined();
  });
});
