import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';
import type {
  CatalogInput,
  ExtensionsSource,
} from '../context/extensions-context';
import { type ExtensionCardModel, toCardModel } from '../core/card-model';
import {
  type EditorialCollectionId,
  matchesEditorialCollection,
} from '../core/collections';
import type { ExtensionsTab } from '../core/route';
import type { ExtensionFailure, ExtensionPlatform } from '../core/types';

/** Pause after typing before the query goes to the service (DSH value). */
export const SEARCH_DEBOUNCE_MS = 250;

export type BrowseView =
  | { t: 'loading' }
  | { t: 'error'; failure: ExtensionFailure }
  | { t: 'empty' }
  | { t: 'no-match'; query: string }
  | {
      t: 'ready';
      cards: ExtensionCardModel[];
      /** A refetch failed; the earlier cards stay. */
      failure?: ExtensionFailure;
    };

export type BrowseInput = {
  profileId: Accessor<string | undefined>;
  tab: Accessor<ExtensionsTab>;
  query: Accessor<string>;
  collection?: Accessor<EditorialCollectionId | undefined>;
  filters: Accessor<
    Pick<CatalogInput, 'category' | 'compat' | 'platform' | 'access'>
  >;
};

export type BrowseState = {
  view: Accessor<BrowseView>;
  /** The query the shown results answer, after the pause. */
  settledQuery: Accessor<string>;
  /** Every loaded row's card, before a collection narrows them. */
  cards: Accessor<ExtensionCardModel[] | undefined>;
  retry(): void;
};

function scopeOf(tab: ExtensionsTab): CatalogInput['scope'] {
  if (tab === 'installed') return 'installed';
  if (tab === 'updates') return 'updates';
  return 'all';
}

export function createBrowse(
  source: Pick<ExtensionsSource, 'catalog'>,
  input: BrowseInput,
  display: { language: Accessor<string>; device: ExtensionPlatform }
): BrowseState {
  const [settledQuery, setSettledQuery] = createSignal(input.query().trim());
  createEffect(
    on(
      () => input.query().trim(),
      (query) => {
        const timer = setTimeout(
          () => setSettledQuery(query),
          SEARCH_DEBOUNCE_MS
        );
        onCleanup(() => clearTimeout(timer));
      },
      { defer: true }
    )
  );

  const catalog = source.catalog(() => {
    const profileId = input.profileId();
    if (!profileId) return undefined;
    const tab = input.tab();
    if (tab === 'guide') return undefined;
    return {
      profileId,
      query: settledQuery(),
      scope: scopeOf(tab),
      ...input.filters(),
    };
  });

  const view = createMemo((): BrowseView => {
    const items = catalog.data();
    const failure = catalog.failure();
    if (items === undefined) {
      if (failure) return { t: 'error', failure };
      return { t: 'loading' };
    }
    const activeCollection =
      input.tab() === 'browse' ? input.collection?.() : undefined;
    const filtered = activeCollection
      ? items.filter((item) =>
          matchesEditorialCollection(item.listing.categories, activeCollection)
        )
      : items;
    if (filtered.length === 0) {
      const query = settledQuery();
      return query ? { t: 'no-match', query } : { t: 'empty' };
    }
    return {
      t: 'ready',
      cards: filtered.map((item) =>
        toCardModel(item, display.language(), display.device)
      ),
      failure,
    };
  });

  const cards = createMemo(() =>
    catalog
      .data()
      ?.map((item) => toCardModel(item, display.language(), display.device))
  );

  return { view, settledQuery, cards, retry: catalog.retry };
}
