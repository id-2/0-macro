import { homePageSearch } from '@app/features/home/home-page-search';
import type { Language } from '@app/lib/i18n';
import type { SplitSearchState } from '@app/lib/split-router';
import { EXAMPLES_EN } from './content/en';
import { EXAMPLES_RU } from './content/ru';
import type { ExampleContent } from './content/types';
import {
  EXAMPLE_CATEGORIES,
  type ExampleCategory,
  type ExamplesSearch,
} from './route';

export const EXAMPLE_IDS = [
  'project-with-tasks',
  'knowledge-base',
  'agent-sessions-review',
  'project-plan',
  'handbook',
  'daily-brief',
  'mail-brief',
  'reply-preparation',
] as const;
export type ExampleId = (typeof EXAMPLE_IDS)[number];

/** Where in the app a person does what the example shows. */
export const EXAMPLE_SECTION_PATHS = {
  tasks: '/tasks',
  projects: '/tasks/projects',
  drive: '/drive',
  kb: '/kb',
  brief: '/home',
  mail: '/mail',
  agents: '/agents',
} as const;
export type ExampleSection = keyof typeof EXAMPLE_SECTION_PATHS;

/** The page to show in sections that have several, as search params. */
export const EXAMPLE_SECTION_SEARCH: Partial<
  Record<ExampleSection, SplitSearchState>
> = {
  brief: { [homePageSearch.namespace]: { view: ['brief'] } },
};

type ExampleDefinition = {
  /** The first is the example's main category; the card shows all of them. */
  categories: readonly [ExampleCategory, ...ExampleCategory[]];
  section: ExampleSection;
};

export const EXAMPLES: Record<ExampleId, ExampleDefinition> = {
  'project-with-tasks': {
    categories: ['team', 'projects'],
    section: 'tasks',
  },
  'knowledge-base': { categories: ['team', 'knowledge'], section: 'kb' },
  'agent-sessions-review': { categories: ['team', 'ai'], section: 'agents' },
  'project-plan': { categories: ['projects'], section: 'projects' },
  handbook: { categories: ['knowledge'], section: 'drive' },
  'daily-brief': { categories: ['ai'], section: 'brief' },
  'mail-brief': { categories: ['communication', 'ai'], section: 'mail' },
  'reply-preparation': { categories: ['communication'], section: 'mail' },
};

export type Example = ExampleDefinition & ExampleContent & { id: ExampleId };

/** The catalog in `language`; languages without their own texts show English. */
export function examplesIn(language: Language): Example[] {
  const content = language === 'ru' ? EXAMPLES_RU : EXAMPLES_EN;

  return EXAMPLE_IDS.map((id) => ({ id, ...EXAMPLES[id], ...content[id] }));
}

export function findExample(
  examples: readonly Example[],
  id: string
): Example | undefined {
  return examples.find((example) => example.id === id);
}

/** Categories that have something to show, with how many examples each has. */
export function categoriesWithExamples(
  examples: readonly Example[]
): { category: ExampleCategory; count: number }[] {
  return EXAMPLE_CATEGORIES.map((category) => ({
    category,
    count: examples.filter((example) => example.categories.includes(category))
      .length,
  })).filter(({ count }) => count > 0);
}

/** Every word of `q` appears in the example's title, summary, or materials' titles. */
export function filterExamples(
  examples: readonly Example[],
  filter: ExamplesSearch
): Example[] {
  const { category } = filter;
  const words = searchText(filter.q ?? '')
    .split(/\s+/)
    .filter(Boolean);

  return examples.filter((example) => {
    if (category && !example.categories.includes(category)) return false;

    const text = searchText(
      [
        example.title,
        example.summary,
        ...example.materials.map((material) => material.title),
      ].join(' ')
    );
    return words.every((word) => text.includes(word));
  });
}

/** People type «е» for «ё», so both read the same. */
function searchText(text: string): string {
  return text.toLowerCase().replaceAll('ё', 'е');
}
