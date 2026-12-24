import { buildSimpleEntityUrl } from '@core/util/url';
import { URL_PARAMS } from './constants';

/**
 * Names a saved view of a document's blocks in a link, a route or a card. The
 * value carries its document: an unprefixed URL key outlives the document it
 * was opened with, and must not open the next one's view of the same name.
 */
export function blockViewParams(
  documentId: string,
  name: string
): Record<string, string> {
  return { [URL_PARAMS.view]: `${documentId}/${name}` };
}

/** The saved view of `documentId` that `value` names, if it names one. */
export function blockViewName(
  value: string | undefined,
  documentId: string
): string | undefined {
  const prefix = `${documentId}/`;
  if (!documentId || !value?.startsWith(prefix)) return;
  return value.slice(prefix.length) || undefined;
}

/** The saved view a document reference in text shows, if it names one. */
export function embeddedViewName(reference: {
  blockName: string;
  documentId: string;
  blockParams?: Record<string, string>;
}): string | undefined {
  if (reference.blockName !== 'md') return;
  return blockViewName(
    reference.blockParams?.[URL_PARAMS.view],
    reference.documentId
  );
}

export function blockViewLink(documentId: string, name: string) {
  return buildSimpleEntityUrl(
    { type: 'md', id: documentId },
    blockViewParams(documentId, name)
  );
}
