import type { LoroDoc, TreeID } from 'loro-crdt';

const SCENE_TREE = 'scene';

type Registers = Readonly<Record<string, unknown>>;

/**
 * Undo and redo that keep the registers of nodes they bring back.
 *
 * Loro undoes a step against the state its author saw. For a node that lies
 * under a parent someone else deleted meanwhile, it moves the node back into
 * the scene and deletes every register the step did not write itself. Such a
 * node has no id or kind, so every replica leaves it out. What it held is
 * written back right after the step.
 */
export function createRegisterKeeper(doc: LoroDoc, origin: string) {
  /** Without a change by someone else there is no such parent. */
  const othersAtStart = countOthers(doc);

  /** What nodes outside the scene hold. They cannot be read afterwards. */
  function hiddenRegisters() {
    const hidden = new Map<TreeID, Registers>();
    const tree = doc.getTree(SCENE_TREE);
    for (const node of tree.getNodes({ withDeleted: true }))
      if (tree.isNodeDeleted(node.id)) hidden.set(node.id, node.data.toJSON());
    return hidden;
  }

  function restore(hidden: ReadonlyMap<TreeID, Registers>) {
    const tree = doc.getTree(SCENE_TREE);
    let restored = false;
    for (const [id, registers] of hidden) {
      if (tree.isNodeDeleted(id)) continue;
      const data = tree.getNodeByID(id)?.data;
      // With its id, Loro brought the node back as its author saw it.
      if (!data || data.get('id') !== undefined) continue;
      for (const [key, value] of Object.entries(registers)) {
        if (data.get(key) !== undefined) continue;
        data.set(key, value as Parameters<typeof data.set>[1]);
        restored = true;
      }
    }
    if (restored) doc.commit({ origin });
  }

  return (step: () => void) => {
    if (countOthers(doc) === othersAtStart) return step();
    const hidden = hiddenRegisters();
    step();
    if (hidden.size) restore(hidden);
  };
}

/** How many operations of other peers the document holds. */
function countOthers(doc: LoroDoc) {
  const version = doc.version();
  const own = doc.peerIdStr;
  let count = 0;
  for (const [peer, operations] of version.toJSON())
    if (peer !== own) count += operations;
  version.free();
  return count;
}
