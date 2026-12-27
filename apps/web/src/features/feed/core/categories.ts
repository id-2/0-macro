import { interfaceLanguage, t } from '@app/lib/i18n';
import type { FeedCategory } from '@queries/rox-feed/rox-feed';

/** The groups categories are filed under, in the order they are shown. */
export const FEED_CATEGORY_GROUPS = [
  'topic',
  'department',
  'industry',
  'everyday_life',
] as const;

type FeedCategoryGroup = (typeof FEED_CATEGORY_GROUPS)[number];

/** Categories the app has its own translated name for. */
const NAMED_CATEGORIES = [
  'ai',
  'product',
  'design',
  'startups',
  'security',
  'devtools',
  'cloud',
  'open_source',
  'leadership',
  'productivity',
  'engineering',
  'design_dept',
  'product_mgmt',
  'marketing',
  'sales',
  'operations',
  'finance',
  'hr',
  'legal',
  'support',
  'saas',
  'fintech',
  'healthcare',
  'ecommerce',
  'edtech',
  'media',
  'gaming',
  'logistics',
  'energy',
  'hardware',
  'health',
  'travel',
  'food',
  'books',
  'culture',
  'science',
  'sports',
  'personal_finance',
  'home',
  'technology',
] as const;

type NamedCategory = (typeof NAMED_CATEGORIES)[number];

function isNamed(slug: string): slug is NamedCategory {
  return (NAMED_CATEGORIES as readonly string[]).includes(slug);
}

/**
 * A category's name in the interface language: the editors' own name first,
 * then the app's, and the bare slug only when neither exists.
 */
export function feedCategoryLabel(
  slug: string,
  categories: readonly FeedCategory[] = []
): string {
  const category = categories.find((entry) => entry.slug === slug);
  const edited =
    interfaceLanguage() === 'ru' ? category?.labelRu : category?.labelEn;
  if (edited) return edited;
  return isNamed(slug) ? t(`feedCategories.${slug}`) : slug;
}

export function feedCategoryGroupLabel(group: FeedCategoryGroup): string {
  return t(`feedCategories.group_${group}`);
}
