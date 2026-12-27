import { createSearchParamsCodec } from '@app/lib/split-router';
import type { SplitContent } from '@components/app/split-layout/layoutManager';
import { z } from 'zod';

/**
 * The folder a document is being read in as a book. It belongs to the pane's
 * history entry, so back and forward return to the same chapter of the same
 * book, and a copied link reopens it.
 */
export const markdownBookSearch = {
  namespace: 'markdown-book',
  schema: z.object({ folderId: z.string() }),
  defaults: { folderId: '' },
};

const markdownBookSearchCodec = createSearchParamsCodec(markdownBookSearch);

/** Split content that opens `chapterId` as a chapter of the book `folderId`. */
export function bookChapterContent(
  folderId: string,
  chapterId: string
): SplitContent {
  return {
    type: 'md',
    id: chapterId,
    entryMetadata: {
      search: {
        [markdownBookSearch.namespace]: markdownBookSearchCodec.serialize({
          folderId,
        })!,
      },
    },
  };
}
