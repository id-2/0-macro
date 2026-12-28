import { t } from '@app/lib/i18n';
import { catchToResult, throwOnErr } from '@core/util/result';
import { type BlockQueryCursor, searchClient } from '@service-search/client';
import { storageServiceClient } from '@service-storage/client';
import {
  keepPreviousData,
  type QueryClient,
  useQuery,
  useQueryClient,
} from '@tanstack/solid-query';
import { type Accessor, createMemo } from 'solid-js';
import type { OutlineBlock } from './block-outline';
import { blockQueryRows } from './block-query';
import type { BlockViewRow } from './block-views';

/** How often an open view reads blocks of other documents again. */
export const RELATED_REFRESH_MS = 60_000;
/** The most ids one condition of a block query takes. */
const IDS_PER_QUERY = 64;
/** The most related blocks the rollups of one view combine. */
const MAX_RELATED = 1_000;
/** The most requests one read of them makes, for views with many rollups. */
const MAX_REQUESTS = 20;
/** The most related blocks one view names. */
const MAX_NAMED_BLOCKS = 200;
/** The most documents one preview request may name; the service refuses more. */
const DOCUMENTS_PER_PREVIEW = 100;
/** How many of their places are looked up at a time. */
const LOOKUPS_AT_ONCE = 6;
/** Blocks rarely move; access to their document is checked on every read. */
const PLACE_STALE_MS = 5 * 60_000;

/** Every block the reader can open that names one of the ids in its relation,
 * or null when there are too many to read: a total over some is wrong. */
export async function fetchAllRelated(
  sources: readonly { relation: string; ids: readonly string[] }[],
  signal?: AbortSignal
) {
  // One block can relate through several properties.
  const rows = new Map<string, BlockViewRow>();
  let requests = 0;
  for (const { relation, ids } of sources)
    for (let start = 0; start < ids.length; start += IDS_PER_QUERY) {
      const values = ids.slice(start, start + IDS_PER_QUERY);
      let after: BlockQueryCursor | null = { documentId: '', nodeId: '' };
      while (after) {
        if (requests++ >= MAX_REQUESTS) return null;
        const from: BlockQueryCursor = after;
        const page = await throwOnErr(
          async () =>
            await searchClient.searchBlocks(
              {
                fields: [{ name: relation, op: 'any_of', values }],
                after: from,
              },
              { signal }
            )
        );
        // A service that cannot continue a query would give a partial total.
        if (page.nextAfter === undefined)
          throw new Error('The related blocks could not all be read');
        for (const row of blockQueryRows(page.items)) rows.set(row.key, row);
        if (rows.size > MAX_RELATED) return null;
        after = page.nextAfter;
      }
    }
  return [...rows.values()];
}

type ObjectPlace = { documentId: string; nodeId: string };

/** Where an object is, or null when the reader cannot open it. */
async function fetchPlace(objectId: string): Promise<ObjectPlace | null> {
  const result = await storageServiceClient.getDocumentObject({ objectId });
  if (result.isOk()) {
    const { documentId, nodeId } = result.value;
    return { documentId, nodeId };
  }
  const hidden = result.error.some(
    ({ code }) => code === 'NOT_FOUND' || code === 'FORBIDDEN'
  );
  if (hidden) return null;
  throw new Error('A related block could not be read');
}

/** Where the first blocks are and what their documents are called, for those the
 * reader can open. */
export async function fetchPlaces(client: QueryClient, ids: readonly string[]) {
  const places = new Map<string, ObjectPlace>();
  const failed: string[] = [];
  const waiting = ids.slice(0, MAX_NAMED_BLOCKS);
  const lookUp = async () => {
    for (let id = waiting.shift(); id; id = waiting.shift()) {
      const objectId = id;
      const result = await catchToResult(
        async () =>
          await client.fetchQuery({
            queryKey: ['block-md', 'object-place', objectId],
            queryFn: async () => await fetchPlace(objectId),
            staleTime: PLACE_STALE_MS,
          })
      );
      // One failed lookup must not take the other names with it.
      if (result.isErr()) failed.push(objectId);
      else if (result.value) places.set(objectId, result.value);
    }
  };
  await Promise.all(Array.from({ length: LOOKUPS_AT_ONCE }, lookUp));
  if (!places.size) return { known: {}, failed };
  const documentIds = [
    ...new Set([...places.values()].map((place) => place.documentId)),
  ];
  const batches: string[][] = [];
  for (
    let start = 0;
    start < documentIds.length;
    start += DOCUMENTS_PER_PREVIEW
  )
    batches.push(documentIds.slice(start, start + DOCUMENTS_PER_PREVIEW));
  const responses = await Promise.all(
    batches.map((document_ids) =>
      throwOnErr(
        async () =>
          await storageServiceClient.getBatchDocumentPreviews({ document_ids })
      )
    )
  );
  const names = new Map(
    responses.flatMap(({ previews }) =>
      previews.flatMap((preview) =>
        preview.type === 'access'
          ? [[preview.document_id, preview.document_name] as const]
          : []
      )
    )
  );
  const known = Object.fromEntries(
    [...places].flatMap(([objectId, place]) => {
      const documentName = names.get(place.documentId);
      return documentName === undefined
        ? []
        : [[objectId, { ...place, documentName }] as const];
    })
  );
  return { known, failed };
}

/**
 * Names the blocks a relation points at: a block of the open document by its
 * text, any other by its document. The names come from what this reader can
 * open, never from the document that holds the relation.
 */
export function createBlockNames(source: {
  documentId: string;
  outline: Accessor<readonly OutlineBlock[]>;
  ids: Accessor<readonly string[]>;
}) {
  const ids = createMemo(() => [...new Set(source.ids())].sort(), [], {
    equals: (a, b) => a.join() === b.join(),
  });
  const client = useQueryClient();
  const places = useQuery(() => ({
    queryKey: ['block-md', 'related-places', ids()],
    queryFn: async () => await fetchPlaces(client, ids()),
    enabled: ids().length > 0,
    // Adding a block must not blank the names already shown.
    placeholderData: keepPreviousData,
    staleTime: RELATED_REFRESH_MS,
    // Places are kept, so this only checks access to their documents again
    // and retries the lookups that failed.
    refetchInterval: RELATED_REFRESH_MS,
    refetchOnWindowFocus: true,
  }));
  const texts = createMemo(
    () => new Map(source.outline().map((row) => [row.id, row.text]))
  );
  return (id: string) => {
    if (!places.isSuccess)
      return places.isError ? t('markdownEditor.relatedUnavailable') : '…';
    const { known, failed } = places.data;
    const place = Object.hasOwn(known, id) ? known[id] : undefined;
    if (!place)
      return places.isPlaceholderData ||
        failed.includes(id) ||
        ids().indexOf(id) >= MAX_NAMED_BLOCKS
        ? '…'
        : t('markdownEditor.relatedUnavailable');
    if (place.documentId === source.documentId)
      // A deleted block keeps its id, but there is nothing left to show.
      return texts().has(place.nodeId)
        ? texts().get(place.nodeId) || t('markdownEditor.emptyBlock')
        : t('markdownEditor.relatedUnavailable');
    return t('markdownEditor.relatedElsewhere', { name: place.documentName });
  };
}
