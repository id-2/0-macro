import { createSearchParamsCodec, isRecord } from '@app/lib/split-router';
import { isBlockAlias, resolveBlockAlias } from '@core/constant/allBlocks';
import { z } from 'zod';
import { URL_PARAMS } from './constants';

export const markdownDetailSearch = {
  namespace: 'markdown-detail',
  schema: z.object({
    documentId: z.string(),
    nodeId: z.string(),
    commentId: z.string(),
    seek: z.string(),
  }),
  defaults: { documentId: '', nodeId: '', commentId: '', seek: '' },
};

export const markdownDetailSearchCodec =
  createSearchParamsCodec(markdownDetailSearch);

/**
 * Route search that opens a markdown document at its referenced block or
 * discussion comment, or undefined for other content. A touch page
 * mounts the document as a full block that ignores its params and can remount
 * while it opens; the route keeps the request so every mount delivers it.
 */
export function markdownCommentRoute(content: {
  type: string;
  id: string;
  params?: unknown;
}) {
  if (!isRecord(content.params)) return;
  const node = content.params[URL_PARAMS.nodeId];
  const comment = content.params[URL_PARAMS.commentId];
  const nodeId = typeof node === 'string' ? node : '';
  const commentId = typeof comment === 'string' ? comment : '';
  const blockType = isBlockAlias(content.type)
    ? resolveBlockAlias(content.type)
    : content.type;
  if (blockType !== 'md' || !(nodeId || commentId)) return;
  return {
    [markdownDetailSearch.namespace]: markdownDetailSearchCodec.serialize({
      documentId: content.id,
      nodeId,
      commentId: nodeId ? '' : commentId,
      seek: crypto.randomUUID(),
    })!,
  };
}
