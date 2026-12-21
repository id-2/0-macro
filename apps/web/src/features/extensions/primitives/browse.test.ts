import { createEffect, createRoot, createSignal } from 'solid-js';
import { expect, it, vi } from 'vitest';
import type { CatalogInput } from '../context/extensions-context';
import type { ExtensionsTab } from '../core/route';
import { createBrowse } from './browse';

it('holds back the catalog search on a direct guide visit and runs it on Browse', () => {
  const requestCatalog = vi.fn<(input: CatalogInput) => void>();
  const [tab, setTab] = createSignal<ExtensionsTab>('guide');
  const dispose = createRoot((dispose) => {
    createBrowse(
      {
        catalog(input) {
          createEffect(() => {
            const request = input();
            if (request) requestCatalog(request);
          });
          return {
            data: () => undefined,
            failure: () => undefined,
            retry() {},
          };
        },
      },
      {
        tab,
        profileId: () => 'p-personal',
        query: () => 'theme',
        filters: () => ({}),
      },
      { language: () => 'en', device: 'web' }
    );
    return dispose;
  });
  try {
    expect(requestCatalog).not.toHaveBeenCalled();
    setTab('browse');
    expect(requestCatalog).toHaveBeenCalledExactlyOnceWith({
      profileId: 'p-personal',
      query: 'theme',
      scope: 'all',
    });
  } finally {
    dispose();
  }
});
