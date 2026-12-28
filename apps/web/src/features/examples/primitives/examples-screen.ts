import type { Language } from '@app/lib/i18n';
import type { SplitSearchState } from '@app/lib/split-router';
import { type Accessor, createMemo } from 'solid-js';
import {
  categoriesWithExamples,
  EXAMPLE_SECTION_PATHS,
  EXAMPLE_SECTION_SEARCH,
  type Example,
  examplesIn,
  filterExamples,
  findExample,
} from '../core/catalog';
import {
  type ExampleCategory,
  type ExamplesSearch,
  examplePath,
} from '../core/route';

/** What the screen reads from the URL and how it changes it. */
export type ExamplesLocation = {
  exampleId: Accessor<string | undefined>;
  search: Accessor<ExamplesSearch>;
  /** `replace` keeps typing out of the pane's history. */
  setSearch: (
    patch: ExamplesSearch,
    options?: { history: 'push' | 'replace' }
  ) => void;
  /** Keeps the catalog's filter, so coming back returns to it. */
  go: (path: string, search?: SplitSearchState) => void;
};

/** State and actions both the desktop and the touch view draw. */
export function createExamplesScreen(
  language: Accessor<Language>,
  location: ExamplesLocation
) {
  const examples = createMemo(() => examplesIn(language()));
  const categories = createMemo(() => categoriesWithExamples(examples()));
  const results = createMemo(() =>
    filterExamples(examples(), location.search())
  );

  return {
    total: () => examples().length,
    categories,
    category: () => location.search().category,
    setCategory: (category: ExampleCategory | undefined) =>
      location.setSearch({ category }),
    query: () => location.search().q ?? '',
    setQuery: (query: string) =>
      location.setSearch({ q: query || undefined }, { history: 'replace' }),
    clearFilter: () =>
      location.setSearch({ q: undefined, category: undefined }),
    results,
    openedId: location.exampleId,
    /** Undefined when the address names an example the catalog doesn't have. */
    opened: () => {
      const id = location.exampleId();
      return id ? findExample(examples(), id) : undefined;
    },
    open: (example: Example) => location.go(examplePath(example.id)),
    openCatalog: () => location.go('/examples'),
    openSection: (example: Example) =>
      location.go(
        EXAMPLE_SECTION_PATHS[example.section],
        EXAMPLE_SECTION_SEARCH[example.section]
      ),
  };
}

export type ExamplesScreen = ReturnType<typeof createExamplesScreen>;
