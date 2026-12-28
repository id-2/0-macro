import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it } from 'vitest';
import { findExample } from '../core/catalog';
import type { ExamplesSearch } from '../core/route';
import { createExamplesScreen, type ExamplesLocation } from './examples-screen';

/** A screen over an address that keeps its history like a pane does. */
function screenWithHistory() {
  const [entries, setEntries] = createSignal<ExamplesSearch[]>([{}]);
  const search = () => entries()[entries().length - 1];
  const went: Parameters<ExamplesLocation['go']>[] = [];
  const screen = createExamplesScreen(() => 'ru', {
    exampleId: () => undefined,
    search,
    setSearch: (patch, options) => {
      const next = { ...search(), ...patch };
      setEntries((current) =>
        options?.history === 'replace'
          ? [...current.slice(0, -1), next]
          : [...current, next]
      );
    },
    go: (...destination) => went.push(destination),
  });

  return {
    screen,
    went,
    shown: () => screen.results().map(({ id }) => id),
    back: () => setEntries((current) => current.slice(0, -1)),
  };
}

describe('the examples screen', () => {
  it('narrows the results by category and query, and clears both', () => {
    createRoot((dispose) => {
      const { screen, shown } = screenWithHistory();

      screen.setCategory('communication');
      expect(shown()).toEqual(['mail-brief', 'reply-preparation']);
      screen.setQuery('жираф');
      expect(shown()).toEqual([]);
      screen.clearFilter();
      expect(shown()).toHaveLength(screen.total());

      dispose();
    });
  });

  it('leaves the search with one step back, however much was typed', () => {
    createRoot((dispose) => {
      const { screen, back } = screenWithHistory();

      screen.setCategory('communication');
      for (const typed of ['б', 'бр', 'бри', 'бриф']) screen.setQuery(typed);
      back();
      expect(screen.query()).toBe('');
      expect(screen.category()).toBeUndefined();

      dispose();
    });
  });

  it('opens the daily brief on its own page of Home, and Mail as it is', () => {
    createRoot((dispose) => {
      const { screen, went } = screenWithHistory();

      for (const id of ['daily-brief', 'mail-brief']) {
        const example = findExample(screen.results(), id);
        if (example) screen.openSection(example);
      }
      expect(went).toEqual([
        ['/home', { homePage: { view: ['brief'] } }],
        ['/mail', undefined],
      ]);

      dispose();
    });
  });
});
