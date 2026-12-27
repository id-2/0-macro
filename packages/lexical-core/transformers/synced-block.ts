import type { ElementTransformer } from '@lexical/markdown';
import type { ElementNode, LexicalNode } from 'lexical';
import {
  $createSyncedBlockNode,
  $isSyncedBlockNode,
  DRAFT_OBJECT_ID,
  getSyncedBlockContent,
  isDocumentObjectId,
  SyncedBlockNode,
} from '../nodes/SyncedBlockNode';
import {
  replaceElementWithUnknownMention,
  UnknownMentionNode,
} from './unknownFallback';

/** Internal Markdown for a synced block: the embedded object's id only. */
export const I_SYNCED_BLOCK: ElementTransformer = {
  dependencies: [SyncedBlockNode, UnknownMentionNode],
  type: 'element',
  regExp: /^<m-synced-block>(.*?)<\/m-synced-block>$/,
  export: (node: LexicalNode) => {
    if (!$isSyncedBlockNode(node)) return null;
    const data = JSON.stringify({ objectId: node.getObjectId() });
    return `<m-synced-block>${data}</m-synced-block>`;
  },
  replace: (parent: ElementNode, _children, match: string[]) => {
    try {
      const { objectId } = JSON.parse(match[1] ?? '');
      if (objectId !== DRAFT_OBJECT_ID && !isDocumentObjectId(objectId)) {
        throw new Error('invalid synced block object id');
      }
      parent.replace($createSyncedBlockNode(objectId));
    } catch (error) {
      console.error('Error in I_SYNCED_BLOCK replace:', error);
      replaceElementWithUnknownMention(parent, 'Unknown Synced Block');
    }
  },
};

/**
 * External Markdown for a synced block: the source content this viewer has
 * read, or a placeholder naming only the object when they have read none.
 */
export const E_SYNCED_BLOCK: ElementTransformer = {
  dependencies: [SyncedBlockNode],
  type: 'element',
  regExp: /$^/,
  export: (node: LexicalNode) => {
    if (!$isSyncedBlockNode(node)) return null;
    const objectId = node.getObjectId();
    if (objectId === DRAFT_OBJECT_ID) return '';
    return (
      getSyncedBlockContent(objectId) ??
      `> Synced block unavailable (${objectId})`
    );
  },
  replace: () => false,
};
