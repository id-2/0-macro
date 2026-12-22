import {
  $applyNodeReplacement,
  type EditorConfig,
  type LexicalNode,
  type LexicalUpdateJSON,
  type NodeKey,
  type SerializedLexicalNode,
  type Spread,
} from 'lexical';
import { type DecoratorComponent, getDecorator } from '../decoratorRegistry';
import { $applyIdFromSerialized } from '../plugins/nodeIdPlugin';
import { $applyPeerIdFromSerialized } from '../plugins/peerIdPlugin';
import { DecoratorBlockNode } from './DecoratorBlockNode';

/**
 * A synced block: an embed of a registered document block (a document object)
 * that lives in another document. The host stores only the object's id; the
 * content is read from, and edited in, the source block, so no copy exists.
 */
export type SerializedSyncedBlockNode = Spread<
  {
    objectId: string;
  },
  SerializedLexicalNode
>;

export type SyncedBlockDecoratorProps = {
  key: NodeKey;
  objectId: string;
};

const OBJECT_ID_PATTERN =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/**
 * The object id of a synced block inserted from the menu whose block has not
 * been picked yet.
 */
export const DRAFT_OBJECT_ID = '';

/** Whether `id` has the shape of a document object id. */
export function isDocumentObjectId(id: unknown): id is string {
  return typeof id === 'string' && OBJECT_ID_PATTERN.test(id);
}

export class SyncedBlockNode extends DecoratorBlockNode<
  DecoratorComponent<SyncedBlockDecoratorProps> | undefined
> {
  __objectId: string;

  static getType(): string {
    return 'synced-block';
  }

  static clone(node: SyncedBlockNode): SyncedBlockNode {
    return new SyncedBlockNode(node.__objectId, node.__key);
  }

  constructor(objectId: string, key?: NodeKey) {
    super(undefined, key);
    this.__objectId = objectId;
  }

  static importJSON(
    serializedNode: SerializedSyncedBlockNode
  ): SyncedBlockNode {
    const node = $createSyncedBlockNode(serializedNode.objectId).updateFromJSON(
      serializedNode
    );
    $applyIdFromSerialized(node, serializedNode);
    $applyPeerIdFromSerialized(node, serializedNode);
    return node;
  }

  updateFromJSON(
    serializedNode: LexicalUpdateJSON<SerializedSyncedBlockNode>
  ): this {
    const node = super.updateFromJSON(serializedNode);
    const { objectId } = serializedNode;
    if (objectId === DRAFT_OBJECT_ID || isDocumentObjectId(objectId)) {
      node.getWritable().__objectId = objectId;
    }
    return node;
  }

  /** Point a draft (or any) synced block at a document object. */
  setObjectId(objectId: string): this {
    const self = this.getWritable();
    self.__objectId = objectId;
    return self;
  }

  exportJSON(): SerializedSyncedBlockNode {
    return {
      ...super.exportJSON(),
      type: SyncedBlockNode.getType(),
      objectId: this.__objectId,
      version: 1,
    };
  }

  createDOM(_config: EditorConfig): HTMLElement {
    const element = document.createElement('div');
    element.dataset.syncedBlock = this.__objectId;
    return element;
  }

  updateDOM(): boolean {
    return false;
  }

  isInline(): false {
    return false;
  }

  /** The host holds no source content, so it contributes no text. */
  getTextContent(): string {
    return '';
  }

  getObjectId(): string {
    return this.getLatest().__objectId;
  }

  decorate() {
    const decorator = getDecorator<SyncedBlockDecoratorProps>(SyncedBlockNode);
    if (!decorator) return;
    const key = this.getKey();
    const objectId = this.__objectId;
    return () => decorator({ key, objectId });
  }
}

export function $createSyncedBlockNode(objectId: string): SyncedBlockNode {
  return $applyNodeReplacement(new SyncedBlockNode(objectId));
}

export function $isSyncedBlockNode(
  node: LexicalNode | null | undefined
): node is SyncedBlockNode {
  return node instanceof SyncedBlockNode;
}

/**
 * Source content this viewer has already read for each embedded object, as
 * Markdown. Export reads it, so an export carries only content the exporting
 * person was allowed to see; anything else exports as a placeholder. Each
 * mounted embed (`reader`) keeps its own entry, so one embed losing access or
 * unmounting does not affect another embed of the same object.
 */
const readableContent = new Map<string, Map<object, string>>();

/** Record the Markdown `reader` read from an object, or forget it. */
export function setSyncedBlockContent(
  objectId: string,
  reader: object,
  markdown: string | undefined
) {
  const readers = readableContent.get(objectId) ?? new Map<object, string>();
  if (markdown === undefined) readers.delete(reader);
  else readers.set(reader, markdown);
  if (readers.size === 0) readableContent.delete(objectId);
  else readableContent.set(objectId, readers);
}

/** The Markdown this viewer read from an object, if any. */
export function getSyncedBlockContent(objectId: string): string | undefined {
  const readers = readableContent.get(objectId);
  return readers ? Array.from(readers.values()).at(-1) : undefined;
}
