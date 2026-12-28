import { z } from 'zod';

// The app's route table reads this file at startup: keep the examples' texts
// out of its imports.

/** In the order the tabs show them. */
export const EXAMPLE_CATEGORIES = [
  'team',
  'projects',
  'knowledge',
  'ai',
  'communication',
] as const;
export type ExampleCategory = (typeof EXAMPLE_CATEGORIES)[number];

/** The filter lives in the URL, so Back from an example returns to it. */
export const examplesSearch = {
  namespace: 'examples',
  schema: z.object({
    q: z.string().optional(),
    category: z.enum(EXAMPLE_CATEGORIES).optional(),
  }),
  defaults: { q: undefined, category: undefined },
};

export type ExamplesSearch = z.infer<typeof examplesSearch.schema>;

export function examplePath(exampleId: string): string {
  return `/examples/${encodeURIComponent(exampleId)}`;
}
