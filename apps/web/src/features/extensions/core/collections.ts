import type { TranslationKey } from '@app/lib/i18n/dictionary';

export type EditorialCollectionId =
  | 'agents'
  | 'docs-and-tasks'
  | 'dev-and-diagnostics';

export type EditorialCollection = {
  readonly id: EditorialCollectionId;
  readonly labelKey: Extract<
    TranslationKey,
    | 'extensions.collectionAgents'
    | 'extensions.collectionDocsAndTasks'
    | 'extensions.collectionDevAndDiagnostics'
  >;
  readonly categories: readonly string[];
};

/**
 * Curated Browse collections shown as non-duplicating filter chips on the
 * Marketplace Browse screen. Filtering stays client-side over the loaded
 * catalog so the unfiltered view always keeps the exact catalog tile count.
 */
export const EDITORIAL_COLLECTIONS: readonly EditorialCollection[] = [
  {
    id: 'agents',
    labelKey: 'extensions.collectionAgents',
    categories: [
      'agents',
      'automation',
      'workflows',
      'research',
      'feedback',
      'chat',
      'conversations',
      'collaboration',
      'messaging',
      'audio',
      'input',
      'browser',
    ],
  },
  {
    id: 'docs-and-tasks',
    labelKey: 'extensions.collectionDocsAndTasks',
    categories: [
      'documents',
      'tasks',
      'notes',
      'knowledge',
      'reference',
      'specs',
      'diagrams',
      'data',
      'search',
      'media',
      'schedule',
      'meetings',
      'directory',
      'import',
      'preview',
      'productivity',
      'connections',
      'connectors',
      'integrations',
    ],
  },
  {
    id: 'dev-and-diagnostics',
    labelKey: 'extensions.collectionDevAndDiagnostics',
    categories: [
      'development',
      'developer',
      'developer-tools',
      'diagnostics',
      'observability',
      'monitoring',
      'builds',
      'review',
      'git',
      'code',
      'files',
      'mobile',
      'navigation',
      'system',
      'utilities',
      'web',
      'extensions',
      'localization',
      'reporting',
      'security',
      'reliability',
      'desktop',
      'governance',
      'appearance',
      'design',
      'accessibility',
    ],
  },
];

const COLLECTION_CATEGORIES = new Map<
  EditorialCollectionId,
  ReadonlySet<string>
>(EDITORIAL_COLLECTIONS.map((col) => [col.id, new Set(col.categories)]));

export function matchesEditorialCollection(
  categories: readonly string[],
  collection: EditorialCollectionId
): boolean {
  const allowed = COLLECTION_CATEGORIES.get(collection);
  if (!allowed) return true;
  return categories.some((category) => allowed.has(category));
}
