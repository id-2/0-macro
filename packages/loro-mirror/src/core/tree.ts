import { freeze } from 'immer';
import {
  type Container,
  type ContainerID,
  isContainer,
  type LoroDoc,
  type LoroEventBatch,
  LoroList,
  LoroMap,
  LoroMovableList,
  LoroTree,
  type LoroTreeNode,
  type TreeID,
} from 'loro-crdt';
import type {
  InferType,
  LoroMapSchema,
  LoroTreeSchema,
  SchemaType,
} from '../schema/types';
import {
  assertTree,
  isContainerSchema,
  isListLikeSchema,
  isLoroTreeSchema,
  isRootSchemaType,
} from '../schema/validators';
import { longestIncreasingSubsequence } from './diff';
import { deepEqual, getRootContainerByType, isObject } from './utils';

type TreeSchema = LoroTreeSchema<LoroMapSchema<Record<string, SchemaType>>>;

const SCHEMA_CONTAINS_TREE = new WeakMap<SchemaType, boolean>();

/** Whether a tree container can appear under `schema`; schemas may be recursive. */
function containsTreeSchema(schema: SchemaType): boolean {
  const known = SCHEMA_CONTAINS_TREE.get(schema);
  if (known !== undefined) return known;
  const visited = new Set<SchemaType>();
  const visit = (current: SchemaType): boolean => {
    if (visited.has(current)) return false;
    visited.add(current);
    if (isLoroTreeSchema(current)) return true;
    if (isListLikeSchema(current)) return visit(current.itemSchema);
    if (current.type === 'loro-map' || isRootSchemaType(current))
      return Object.values(current.definition).some(visit);
    return false;
  };
  const contains = visit(schema);
  SCHEMA_CONTAINS_TREE.set(schema, contains);
  return contains;
}

/**
 * The data last read from each native tree node, so a change to one node does
 * not read the others again. Nodes keep their data's identity until a batch
 * touches them.
 */
export class TreeNodeData {
  private data = new Map<string, unknown>();
  /** What a changed node held before, to keep its identity if it comes back. */
  private stale = new Map<string, unknown>();

  read(node: LoroTreeNode, schema: SchemaType): unknown {
    const { id } = node;
    if (this.data.has(id)) return this.data.get(id);
    const read = readContainer(node.data, schema, this);
    const previous = this.stale.get(id);
    this.stale.delete(id);
    const data =
      previous !== undefined && deepEqual(previous, read)
        ? previous
        : freeze(read, true);
    this.data.set(id, data);
    return data;
  }

  /** Data written to a node is read back on the next read; a read that finds
   * the same value returns `written`. */
  write(id: TreeID, written: unknown) {
    this.data.delete(id);
    this.stale.set(id, written);
  }

  /** Forget what a native batch changed. */
  onBatch(batch: LoroEventBatch) {
    for (const event of batch.events) {
      // A path passes through the node that holds the changed container.
      for (const part of event.path) this.forget(part);
      if (event.diff.type === 'tree')
        for (const change of event.diff.diff)
          if (change.action !== 'move') this.forget(change.target);
    }
  }

  private forget(id: string | number) {
    if (typeof id !== 'string' || !this.data.has(id)) return;
    this.stale.set(id, this.data.get(id));
    this.data.delete(id);
  }
}

/**
 * Whether a node lost the register that names it. Undoing a move out of a
 * parent someone else deleted leaves such a node until its registers are
 * written back, and older clients never wrote them back. It is left out with
 * its subtree, and writes keep it, so one node cannot make a document
 * unreadable.
 */
function isErased(schema: TreeSchema, data: unknown): boolean {
  return (
    isObject(data) &&
    schema.idSelector(data as InferType<typeof schema.nodeSchema>) === undefined
  );
}

/**
 * Read containers through their schemas: Loro's JSON tree includes native IDs.
 * Subtrees without a tree read as one native `toJSON`, which is the same value
 * without a call into Loro per container.
 */
export function readContainer(
  container: Container,
  schema: SchemaType | undefined,
  nodeData: TreeNodeData
): unknown {
  if (!schema || !containsTreeSchema(schema)) return container.toJSON();
  if (container instanceof LoroTree && schema && isLoroTreeSchema(schema)) {
    const visit = (nodes: ReturnType<LoroTree['roots']>): unknown[] =>
      nodes.flatMap((node) => {
        const data = nodeData.read(node, schema.nodeSchema);
        if (isErased(schema, data)) return [];
        return [{ data, children: visit(node.children() ?? []) }];
      });
    const value = visit(container.roots());
    assertTree(schema, value);
    return value;
  }
  if (container instanceof LoroMap && schema?.type === 'loro-map') {
    return Object.fromEntries(
      container.keys().map((key) => {
        const child = container.get(key);
        return [
          key,
          isContainer(child)
            ? readContainer(child, schema.definition[key], nodeData)
            : child,
        ];
      })
    );
  }
  if (
    (container instanceof LoroList || container instanceof LoroMovableList) &&
    schema &&
    isListLikeSchema(schema)
  ) {
    return container
      .toArray()
      .map((child) =>
        isContainer(child)
          ? readContainer(child, schema.itemSchema, nodeData)
          : child
      );
  }
  return container.toJSON();
}

export function readDocument(
  doc: LoroDoc,
  schema: SchemaType | undefined,
  nodeData: TreeNodeData
): Record<string, unknown> {
  const fields =
    schema && isRootSchemaType(schema)
      ? Object.entries(schema.definition).filter(
          ([, field]) => isContainerSchema(field) && containsTreeSchema(field)
        )
      : [];
  if (!fields.length) return doc.toJSON();

  // `toJSON` on the document would also read every node of its trees.
  const treeFields = new Map(fields);
  const roots: Record<string, ContainerID> = doc.getShallowValue();
  return Object.fromEntries(
    Object.entries(roots).map(([key, id]) => {
      const field = treeFields.get(key);
      if (!field) return [key, doc.getContainerById(id)?.toJSON()];
      const container = getRootContainerByType(
        doc,
        key,
        field.getContainerType()!
      );
      return [key, readContainer(container, field, nodeData)];
    })
  );
}

/** Native creates/moves/deletes, retaining the data map of every surviving ID. */
export function updateTree(
  tree: LoroTree,
  schema: TreeSchema,
  beforeValue: unknown,
  nextValue: unknown,
  nodeData: TreeNodeData,
  updateData: (
    map: LoroMap,
    before: unknown,
    next: unknown,
    schema: SchemaType
  ) => void
) {
  assertTree(schema, beforeValue);
  assertTree(schema, nextValue);
  tree.enableFractionalIndex(0);
  const flatten = (
    nodes: typeof nextValue,
    parent: string | undefined,
    result = new Map<
      string,
      { node: (typeof nodes)[number]; parent: string | undefined }
    >()
  ) => {
    for (const node of nodes) {
      const id = schema.idSelector(node.data);
      result.set(id, { node, parent });
      flatten(node.children, id, result);
    }
    return result;
  };
  const before = flatten(beforeValue, undefined),
    next = flatten(nextValue, undefined);
  const handles = new Map(
    tree.getNodes().flatMap((node) => {
      const data = nodeData.read(node, schema.nodeSchema);
      if (isErased(schema, data)) return [];
      // Node data has already passed the complete tree validation above.
      const singleton = [{ data, children: [] }];
      assertTree(schema, singleton);
      return [[schema.idSelector(singleton[0]!.data), node] as const];
    })
  );
  const reparent = new Set<string>();
  for (const [id, entry] of next) {
    let handle = handles.get(id);
    if (!handle) {
      handle = tree.createNode();
      handles.set(id, handle);
    }
    const old = before.get(id);
    if (!old || old.parent !== entry.parent) reparent.add(id);
    if (old && old.node.data === entry.node.data) continue;
    nodeData.write(handle.id, entry.node.data);
    updateData(
      handle.data,
      old?.node.data ?? {},
      entry.node.data,
      schema.nodeSchema
    );
  }
  // Detach first: reversing an ancestor/descendant relationship must not cause
  // a temporary cycle. Extract survivors before deleting an old parent.
  for (const id of reparent) handles.get(id)!.move();
  for (const [id, entry] of next) {
    if (reparent.has(id))
      handles
        .get(id)!
        .move(entry.parent ? handles.get(entry.parent) : undefined);
  }
  for (const [id, entry] of before) {
    if (!next.has(id) && (!entry.parent || next.has(entry.parent)))
      tree.delete(handles.get(id)!.id);
  }
  function order(
    nodes: InferType<TreeSchema>,
    oldNodes: InferType<TreeSchema>,
    parent?: string
  ) {
    const oldIndices = new Map(
      oldNodes.map((node, index) => [schema.idSelector(node.data), index])
    );
    const common = nodes
      .map((node) => schema.idSelector(node.data))
      .filter((id) => oldIndices.has(id) && !reparent.has(id));
    const stable = new Set(
      longestIncreasingSubsequence(common.map((id) => oldIndices.get(id)!)).map(
        (index) => common[index]
      )
    );
    for (let i = nodes.length - 1; i >= 0; i--) {
      const node = nodes[i]!,
        id = schema.idSelector(node.data);
      if (!stable.has(id)) {
        const after = nodes[i + 1];
        if (after)
          handles
            .get(id)!
            .moveBefore(handles.get(schema.idSelector(after.data))!);
        else handles.get(id)!.move(parent ? handles.get(parent) : undefined);
      }
      order(node.children, before.get(id)?.node.children ?? [], id);
    }
  }
  if (!deepEqual(beforeValue, nextValue)) order(nextValue, beforeValue);
}
