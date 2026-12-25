import { t } from '@app/lib/i18n';
import { throwOnErr } from '@core/util/result';
import { searchClient } from '@service-search/client';
import { storageServiceClient } from '@service-storage/client';
import { useQuery } from '@tanstack/solid-query';
import { type Accessor, createMemo } from 'solid-js';
import type { OutlineBlock } from './block-outline';
import { blockQueryRows } from './block-query';
import type { BlockViewRow } from './block-views';

/** How often an open view reads blocks of other documents again. */
export const RELATED_REFRESH_MS = 15_000;
/** The most ids one condition of a block query takes. */
const IDS_PER_QUERY = 64;
/** The search service continues a query no further than this. */
const LAST_OFFSET = 9_900;

/** Every block the reader can open that names one of `ids` in `relation`. */
async function fetchRelated(relation: string, ids: readonly string[]) {
  const rows = new Map<string, BlockViewRow>();
  for (let start = 0; start < ids.length; start += IDS_PER_QUERY) {
    const fields = [
      {
        name: relation,
        op: 'any_of' as const,
        values: ids.slice(start, start + IDS_PER_QUERY),
      },
    ];
    let offset: number | null = 0;
    while (offset !== null) {
      const from: number = offset;
      const page = await throwOnErr(
        async () => await searchClient.searchBlocks({ fields, offset: from })
      );
      for (const row of blockQueryRows(page.items)) rows.set(row.key, row);
      // A total over only some of the blocks would be wrong, so fail instead.
      if (page.nextOffset === undefined || from >= LAST_OFFSET)
        throw new Error('The related blocks could not all be read');
      offset = page.nextOffset;
    }
  }
  return [...rows.values()];
}

export async function fetchAllRelated(
  sources: readonly { relation: string; ids: readonly string[] }[]
) {
  const found = await Promise.all(
    sources.map(({ relation, ids }) => fetchRelated(relation, ids))
  );
  // One block can relate through several properties.
  return [...new Map(found.flat().map((row) => [row.key, row])).values()];
}

type ObjectPlace = { documentId: string; nodeId: string; documentName: string };

/** Where each object is now; those the reader cannot open are left out. */
async function fetchPlaces(ids: readonly string[]) {
  const objects = await Promise.all(
    ids.map(async (objectId) => {
      const result = await storageServiceClient.getDocumentObject({ objectId });
      if (result.isOk()) return result.value;
      const hidden = result.error.some(
        ({ code }) => code === 'NOT_FOUND' || code === 'FORBIDDEN'
      );
      if (!hidden) throw new Error('A related block could not be read');
      return undefined;
    })
  );
  const known = objects.filter((object) => object !== undefined);
  if (!known.length) return {};
  const { previews } = await throwOnErr(
    async () =>
      await storageServiceClient.getBatchDocumentPreviews({
        document_ids: [...new Set(known.map(({ documentId }) => documentId))],
      })
  );
  const names = new Map(
    previews.flatMap((preview) =>
      preview.type === 'access'
        ? [[preview.document_id, preview.document_name] as const]
        : []
    )
  );
  return Object.fromEntries(
    known.flatMap(({ objectId, documentId, nodeId }) => {
      const documentName = names.get(documentId);
      return documentName === undefined
        ? []
        : [[objectId, { documentId, nodeId, documentName }] as const];
    })
  );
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
  const places = useQuery(() => ({
    queryKey: ['block-md', 'related-places', ids()],
    queryFn: async (): Promise<Record<string, ObjectPlace>> =>
      await fetchPlaces(ids()),
    enabled: ids().length > 0,
    staleTime: RELATED_REFRESH_MS,
    refetchInterval: RELATED_REFRESH_MS,
  }));
  const texts = createMemo(
    () => new Map(source.outline().map((row) => [row.id, row.text]))
  );
  return (id: string) => {
    if (!places.isSuccess)
      return places.isError ? t('markdownEditor.relatedUnavailable') : '…';
    const place = Object.hasOwn(places.data, id) ? places.data[id] : undefined;
    if (!place) return t('markdownEditor.relatedUnavailable');
    if (place.documentId === source.documentId && texts().has(place.nodeId))
      return texts().get(place.nodeId) || t('markdownEditor.emptyBlock');
    return t('markdownEditor.relatedElsewhere', { name: place.documentName });
  };
}
