import { URL_PARAMS } from '@app/features/block-md/constants';
import type { DocumentObject } from '@service-storage/client';
import type { Result } from 'neverthrow';

/** Where a block's permanent link opens: its document, at the block. */
export function blockObjectHref(object: {
  documentId: string;
  nodeId: string;
}) {
  const search = new URLSearchParams({ [URL_PARAMS.nodeId]: object.nodeId });
  return `/md/${encodeURIComponent(object.documentId)}?${search}`;
}

/** What opening a permanent link leads to: the block, a link that names
 * nothing the person can view, or a failure worth retrying. */
export type BlockObjectTarget =
  | { type: 'open'; href: string }
  | { type: 'missing' }
  | { type: 'failed' };

export function blockObjectTarget(
  result: Result<DocumentObject, readonly { code: string }[]>
): BlockObjectTarget {
  if (result.isOk())
    return { type: 'open', href: blockObjectHref(result.value) };
  return result.error.some((error) => error.code === 'NOT_FOUND')
    ? { type: 'missing' }
    : { type: 'failed' };
}
