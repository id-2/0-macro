import type {
  BlockQueryItem,
  BlockQueryRequest,
} from '@service-search/client';
import type { Field } from './block-data';
import type { BlockViewConfig, BlockViewRow } from './block-views';

/** The most blocks a view across documents reads. */
export const WORKSPACE_ROW_LIMIT = 100;

const FIELD_TYPES: Record<Field['type'], true> = {
  text: true,
  number: true,
  date: true,
  checkbox: true,
};

function fieldType(type: string): type is Field['type'] {
  return Object.hasOwn(FIELD_TYPES, type);
}

/**
 * What a view across documents asks the search service for. Only the tag
 * narrows the index query: text and rule conditions compare case-blind and
 * by substring, which the index does not, so they run on the rows returned.
 */
export function blockQueryRequest(config: BlockViewConfig): BlockQueryRequest {
  const tag = config.tag.trim();
  return { tags: tag ? [tag] : [], limit: WORKSPACE_ROW_LIMIT };
}

/** Rows of a view across documents, one per block the service returned. */
export function blockQueryRows(items: readonly BlockQueryItem[]) {
  return items.map(
    (item): BlockViewRow => ({
      key: `${item.documentId}:${item.nodeId}`,
      id: item.nodeId,
      depth: 0,
      text: item.text,
      heading: false,
      hasChildren: false,
      tags: item.tags,
      fields: Object.fromEntries(item.fields.map((f) => [f.name, f.value])),
      fieldTypes: Object.fromEntries(
        item.fields.flatMap((f) =>
          fieldType(f.type) ? [[f.name, f.type] as const] : []
        )
      ),
      source: { documentId: item.documentId, documentName: item.documentName },
    })
  );
}
