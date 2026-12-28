import { describe, expect, it } from 'vitest';
import { categoriesWithExamples, examplesIn, filterExamples } from './catalog';
import { EXAMPLE_CATEGORIES } from './route';

const ids = (examples: { id: string }[]) => examples.map(({ id }) => id);

describe('the catalog', () => {
  it('has an example in every category', () => {
    const shown = categoriesWithExamples(examplesIn('en'));

    expect(shown.map(({ category }) => category)).toEqual([
      ...EXAMPLE_CATEGORIES,
    ]);
  });

  it('leaves out a category that has no examples', () => {
    const withoutTeam = examplesIn('en').filter(
      (example) => !example.categories.includes('team')
    );

    expect(
      categoriesWithExamples(withoutTeam).map(({ category }) => category)
    ).toEqual(['projects', 'knowledge', 'ai', 'communication']);
  });

  it.each(['en', 'ru'] as const)(
    'gives every example materials to read in %s',
    (language) => {
      for (const example of examplesIn(language)) {
        expect(example.materials.length, example.id).toBeGreaterThan(0);
        for (const material of example.materials) {
          const content =
            material.kind === 'document' ? material.markdown : material.tasks;
          expect(
            content.length,
            `${example.id}/${material.id}`
          ).toBeGreaterThan(0);
        }
      }
    }
  );

  it('shows the same materials in both languages', () => {
    const shape = (language: 'en' | 'ru') =>
      examplesIn(language).map(({ id, materials }) => ({
        id,
        materials: materials.map((material) => ({
          id: material.id,
          kind: material.kind,
          statuses:
            material.kind === 'tasks'
              ? material.tasks.map(({ status }) => status)
              : [],
        })),
      }));

    expect(shape('ru')).toEqual(shape('en'));
  });

  it('shows English to a language without its own texts', () => {
    expect(examplesIn('de')).toEqual(examplesIn('en'));
  });
});

describe('filterExamples', () => {
  const examples = examplesIn('ru');

  it('keeps the examples of a category, including extra ones', () => {
    expect(ids(filterExamples(examples, { category: 'ai' }))).toEqual([
      'agent-sessions-review',
      'daily-brief',
      'mail-brief',
    ]);
  });

  it('finds words in any order and case, with «е» for «ё»', () => {
    expect(ids(filterExamples(examples, { q: '  БРИФ почтовый ' }))).toEqual([
      'mail-brief',
    ]);
    expect(ids(filterExamples(examples, { q: 'ждет' }))).toEqual([
      'daily-brief',
    ]);
  });

  it('finds an example by the title of its material', () => {
    expect(ids(filterExamples(examples, { q: 'риски и решения' }))).toContain(
      'project-plan'
    );
  });

  it('applies the category and the query together', () => {
    expect(
      filterExamples(examples, { category: 'knowledge', q: 'бриф' })
    ).toEqual([]);
  });
});
