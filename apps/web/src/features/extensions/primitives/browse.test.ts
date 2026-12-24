import { createEffect, createRoot, createSignal } from 'solid-js';
import { expect, it, vi } from 'vitest';
import type { CatalogInput } from '../context/extensions-context';
import type { ExtensionsTab } from '../core/route';
import { createFakeBots } from '../tests/fake-bots';
import { createFakeExtensionsService } from '../tests/fake-source';
import { AGENT_GRAPH_ID } from '../tests/fixtures';
import { createBrowse } from './browse';
import { createExtensionsScreen } from './screen';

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
            loading: () => false,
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

it.each([false, true])(
  'keeps the catalog and the selected tab in sync on a direct Guide visit (initially enabled: %s)',
  (initiallyEnabled) => {
    const service = createFakeExtensionsService();
    const [guideEnabled, setGuideEnabled] = createSignal(initiallyEnabled);
    const { screen, dispose } = createRoot((dispose) => ({
      dispose,
      screen: createExtensionsScreen(
        {
          source: service.source,
          bots: createFakeBots().bots,
          language: () => 'ru',
          device: 'web',
          newOperationId: () => 'unused',
        },
        {
          tab: () => 'guide',
          packageId: () => undefined,
          search: () => ({ q: 'Граф агентов' }),
        },
        {
          go() {},
          setSearch() {},
          openFirstRun() {},
          openConnections() {},
          announceBot() {},
          openBot() {},
          openBotChat() {},
          restart() {},
        },
        guideEnabled
      ),
    }));

    try {
      if (initiallyEnabled) {
        expect(screen.location.tab()).toBe('guide');
        expect(screen.browse.view().t).toBe('loading');
      }
      setGuideEnabled(false);
      expect(screen.location.tab()).toBe('browse');
      expect(screen.browse.view()).toMatchObject({
        t: 'ready',
        cards: [{ id: AGENT_GRAPH_ID }],
      });

      setGuideEnabled(true);
      expect(screen.location.tab()).toBe('guide');
      expect(screen.browse.view().t).toBe('loading');
    } finally {
      dispose();
    }
  }
);
