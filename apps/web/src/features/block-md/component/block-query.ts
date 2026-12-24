import type { BlockQueryItem, BlockQueryRequest } from '@service-search/client';
import type { Field } from './block-data';
import type { BlockViewConfig, BlockViewRow } from './block-views';

/** The most blocks a view across documents reads. */
export const WORKSPACE_ROW_LIMIT = 100;

const FIELD_TYPES: Record<Field['type'], true> = {
  text: true,
  number: true,
  date: true,
  checkbox: true,
  location: true,
};

function fieldType(type: string): type is Field['type'] {
  return Object.hasOwn(FIELD_TYPES, type);
}

/**
 * What a view across documents asks the search service for. The service
 * returns only its first blocks, so every condition it can apply narrows the
 * index query: the tag, and a field equal to a value when all conditions must
 * hold. The index compares values exactly, so across documents such a
 * condition also matches case exactly. The text search and other conditions
 * compare by substring or order, which the index does not; they run on the
 * rows returned.
 */
export function blockQueryRequest(config: BlockViewConfig): BlockQueryRequest {
  const tag = config.tag.trim();
  const rules = config.rules;
  const fields =
    rules?.match === 'all' || rules?.conditions.length === 1
      ? rules.conditions.flatMap(({ column, op, value }) =>
          op === 'equals' && column.startsWith('field:')
            ? [
                {
                  name: column.slice(6),
                  op: 'any_of' as const,
                  values: [value],
                },
              ]
            : []
        )
      : [];
  return { tags: tag ? [tag] : [], fields, limit: WORKSPACE_ROW_LIMIT };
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
