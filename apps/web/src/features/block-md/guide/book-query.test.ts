import { err, ok } from 'neverthrow';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const storage = vi.hoisted(() => ({
  getProject: vi.fn(),
  getContent: vi.fn(),
  getBatchDocumentPreviews: vi.fn(),
}));

vi.mock('@service-storage/client', () => ({
  storageServiceClient: {
    projects: {
      getProject: storage.getProject,
      getContent: storage.getContent,
    },
    getBatchDocumentPreviews: storage.getBatchDocumentPreviews,
  },
}));
vi.mock('@service-search/client', () => ({ searchClient: {} }));

import { readingOrder } from './book';
import { fetchBook } from './book-query';

const doc = (
  id: string,
  name: string,
  extra: Record<string, unknown> = {}
) => ({
  item: {
    type: 'document',
    id,
    name,
    fileType: 'md',
    owner: 'owner',
    documentVersionId: 1,
    ...extra,
  },
  userAccessLevel: 'view',
});
const folder = (id: string, name: string) => ({
  item: { type: 'project', id, name, userId: 'owner' },
  userAccessLevel: 'view',
});

describe('fetchBook', () => {
  let revoked: Set<string>;

  beforeEach(() => {
    revoked = new Set();
    storage.getProject.mockResolvedValue(
      ok({ projectMetadata: { id: 'root', name: 'Handbook' } })
    );
    storage.getContent.mockImplementation(async ({ id }: { id: string }) =>
      ok({
        error: false,
        data:
          id === 'root'
            ? [
                doc('intro', '1 Intro'),
                doc('task', '2 Task', { subType: { type: 'task' } }),
                doc('pdf', '3 Slides', { fileType: 'pdf' }),
                doc('trashed', '4 Old', { deletedAt: '2026-01-01' }),
                doc('neighbour', '5 Neighbour'),
                folder('guides', '6 Guides'),
              ]
            : id === 'guides'
              ? [doc('setup', 'Setup')]
              : [],
      })
    );
    storage.getBatchDocumentPreviews.mockImplementation(
      async ({ document_ids }: { document_ids: string[] }) =>
        ok({
          previews: document_ids.map((id) => ({
            document_id: id,
            type: revoked.has(id) ? 'no_access' : 'access',
          })),
        })
    );
  });

  it('reads plain Markdown pages of the folder and its subfolders', async () => {
    const book = await fetchBook('root');

    expect(book.name).toBe('Handbook');
    expect(readingOrder(book.children).map((chapter) => chapter.id)).toEqual([
      'intro',
      'neighbour',
      'setup',
    ]);
  });

  it('hides a neighbouring page once its access is revoked', async () => {
    const before = readingOrder((await fetchBook('root')).children);
    revoked.add('neighbour');
    const after = readingOrder((await fetchBook('root')).children);

    expect(before.map((chapter) => chapter.id)).toContain('neighbour');
    expect(after.map((chapter) => chapter.id)).toEqual(['intro', 'setup']);
  });

  it('fails instead of showing an empty book when the folder cannot be read', async () => {
    storage.getContent.mockResolvedValue(err([{ code: 'SERVER_ERROR' }]));

    await expect(fetchBook('root')).rejects.toThrow();
  });

  it('hides a section whose only page is no longer readable', async () => {
    revoked.add('setup');
    const book = await fetchBook('root');

    expect(book.children.map((node) => node.id)).toEqual([
      'intro',
      'neighbour',
    ]);
  });
});
