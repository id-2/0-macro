import { QUERY_FILTERS_BASE } from '@app/features/next-soup/filters/query-filters';
import { throwOnErr } from '@core/util/result';
import { searchClient } from '@service-search/client';
import { storageServiceClient } from '@service-storage/client';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import { type Book, type BookEntry, buildBook } from './book';

/**
 * Folders read per book. A larger tree is cut off and the book says so,
 * rather than issuing an unbounded number of reads on every chapter.
 */
const MAX_SECTIONS = 200;
/** Folder listings requested at once. */
const CONTENT_CONCURRENCY = 8;
/** Documents whose access is checked in one preview request. */
const PREVIEW_BATCH = 100;

export const bookKeys = {
  all: ['markdown-book'] as const,
  /**
   * Keyed by the chapter being read too, so a read still in flight for an
   * earlier chapter is never taken as this chapter's access check.
   */
  book: (folderId: string, chapterId: string) =>
    ['markdown-book', 'tree', folderId, chapterId] as const,
  search: (folderId: string, query: string, ids: readonly string[]) =>
    ['markdown-book', 'search', folderId, query, ids] as const,
};

/**
 * Reads `folderId` and its subfolders breadth first and keeps the plain
 * Markdown documents the reader can open right now. The folder listing
 * reports access inherited from the folder, so every chapter's own access is
 * confirmed through the document previews: a page whose sharing was revoked
 * reports no access there and is left out of the book.
 */
export async function fetchBook(folderId: string): Promise<Book> {
  const folder = await throwOnErr(() =>
    storageServiceClient.projects.getProject({ id: folderId })
  );

  const entries: BookEntry[] = [];
  let level = [folderId];
  const seen = new Set(level);
  let truncated = false;
  // Level by level, a few folder listings at a time.
  while (level.length > 0) {
    const contents = [];
    for (let start = 0; start < level.length; start += CONTENT_CONCURRENCY)
      contents.push(
        ...(await Promise.all(
          level
            .slice(start, start + CONTENT_CONCURRENCY)
            .map((id) => storageServiceClient.projects.getContent({ id }))
        ))
      );
    const next: string[] = [];
    contents.forEach((content, index) => {
      const parentId = level[index];
      // A subfolder the reader cannot list contributes nothing; a failed
      // read of the book's own folder must not look like an empty book.
      if (content.isErr()) {
        if (parentId === folderId) throw new Error('Book folder unavailable');
        return;
      }
      for (const { item } of content.value.data) {
        if (item.type === 'project') {
          if (item.deletedAt || seen.has(item.id)) continue;
          if (seen.size >= MAX_SECTIONS) {
            truncated = true;
            continue;
          }
          seen.add(item.id);
          next.push(item.id);
          entries.push({
            kind: 'section',
            id: item.id,
            name: item.name,
            parentId,
          });
        } else if (
          item.type === 'document' &&
          item.fileType === 'md' &&
          !item.subType &&
          !item.deletedAt
        ) {
          entries.push({
            kind: 'chapter',
            id: item.id,
            name: item.name,
            parentId,
          });
        }
      }
    });
    level = next;
  }

  const chapterIds = entries.flatMap((entry) =>
    entry.kind === 'chapter' ? [entry.id] : []
  );
  const batches: string[][] = [];
  for (let start = 0; start < chapterIds.length; start += PREVIEW_BATCH)
    batches.push(chapterIds.slice(start, start + PREVIEW_BATCH));
  const previews = await Promise.all(
    batches.map((document_ids) =>
      throwOnErr(() =>
        storageServiceClient.getBatchDocumentPreviews({ document_ids })
      )
    )
  );
  const readable = new Set(
    previews.flatMap((batch) =>
      batch.previews.flatMap((preview) =>
        preview.type === 'access' ? [preview.document_id] : []
      )
    )
  );

  return {
    ...buildBook(
      { id: folderId, name: folder.projectMetadata.name },
      entries,
      (id) => readable.has(id)
    ),
    truncated,
  };
}

/**
 * The book of a folder. Every chapter mounts its own document, so reading the
 * book again on each mount keeps revoked pages out of the tree as the reader
 * moves through it.
 */
export function bookQueryOptions(folderId: string, chapterId: string) {
  return queryOptions({
    queryKey: bookKeys.book(folderId, chapterId),
    queryFn: () => fetchBook(folderId),
    enabled: !!folderId,
    staleTime: 0,
    refetchOnMount: 'always',
  });
}

/**
 * The book as read since this chapter mounted. A cached read from an earlier
 * chapter may still list a page whose access has since been revoked, and a
 * failed refresh keeps that read, so neither is ever shown.
 */
export function useCurrentBook(
  folderId: Accessor<string>,
  chapterId: Accessor<string>
) {
  const query = useQuery(() => bookQueryOptions(folderId(), chapterId()));
  return {
    query,
    book: () =>
      query.isFetchedAfterMount && !query.isError ? query.data : undefined,
  };
}

export type BookSearchHit = {
  chapterId: string;
  name: string;
  /** Highlighted text of the best content match, when the match was in it. */
  snippet?: string;
};

const SEARCH_PAGE_SIZE = 50;

/**
 * Full-text search over the book's chapters. The search service applies the
 * reader's access itself, and the request names only chapters the book holds,
 * so a hit never points outside the book.
 */
export async function searchBook(
  query: string,
  chapterIds: readonly string[],
  signal?: AbortSignal
): Promise<BookSearchHit[]> {
  if (!query.trim() || chapterIds.length === 0) return [];
  const page = await throwOnErr(() =>
    searchClient.search(
      {
        params: { page_size: SEARCH_PAGE_SIZE },
        request: {
          query,
          match_type: 'partial',
          search_on: 'name_content',
          filters: {
            ...QUERY_FILTERS_BASE,
            document_filters: { document_ids: [...chapterIds] },
          },
        },
      },
      { signal }
    )
  );
  const allowed = new Set(chapterIds);
  return page.results.flatMap((result): BookSearchHit[] => {
    if (result.type !== 'document' || !('document_id' in result)) return [];
    if (!allowed.has(result.document_id)) return [];
    const snippet = result.document_search_results
      .flatMap((match) => match.highlight.content ?? [])
      .at(0);
    return [
      {
        chapterId: result.document_id,
        name: result.document_name,
        ...(snippet ? { snippet } : {}),
      },
    ];
  });
}

export function bookSearchQueryOptions(
  folderId: string,
  query: string,
  chapterIds: readonly string[]
) {
  return queryOptions({
    queryKey: bookKeys.search(folderId, query, chapterIds),
    queryFn: ({ signal }) => searchBook(query, chapterIds, signal),
    enabled: !!query.trim() && chapterIds.length > 0,
    staleTime: 30 * 1000,
  });
}
