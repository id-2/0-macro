import { storageServiceClient } from '@service-storage/client';
import { QueryClient } from '@tanstack/solid-query';
import { ok } from 'neverthrow';
import { afterEach, expect, it, vi } from 'vitest';
import { fetchPlaces } from './block-related';

afterEach(() => vi.restoreAllMocks());

it('names related blocks from more documents than one preview request may hold', async () => {
  vi.spyOn(storageServiceClient, 'getDocumentObject').mockImplementation(
    async ({ objectId }) =>
      ok({ documentId: `doc-${objectId}`, nodeId: 'n1' }) as never
  );
  const previews = vi
    .spyOn(storageServiceClient, 'getBatchDocumentPreviews')
    .mockImplementation(
      async ({ document_ids }) =>
        ok({
          previews: document_ids.map((document_id) =>
            document_id === 'doc-149'
              ? { type: 'no_access', document_id }
              : {
                  type: 'access',
                  document_id,
                  document_name: `Name of ${document_id}`,
                }
          ),
        }) as never
    );

  const ids = Array.from({ length: 150 }, (_, index) => String(index));
  const { known, failed } = await fetchPlaces(new QueryClient(), ids);

  const sizes = previews.mock.calls.map(([args]) => args.document_ids.length);
  expect(sizes).toEqual([100, 50]);
  expect(failed).toEqual([]);
  expect(Object.keys(known)).toHaveLength(149);
  expect(known['120']?.documentName).toBe('Name of doc-120');
  expect(known['149']).toBeUndefined();
});
