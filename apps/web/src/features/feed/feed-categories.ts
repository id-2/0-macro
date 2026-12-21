export type FeedCategoryGroupId =
  | 'topic'
  | 'department'
  | 'industry'
  | 'everyday_life';

export type FeedCategory = {
  slug: string;
  label: string;
  group: FeedCategoryGroupId;
};

export type FeedCategoryGroup = {
  id: FeedCategoryGroupId;
  title: string;
  categories: readonly FeedCategory[];
};

export const FEED_CATEGORY_GROUPS: readonly FeedCategoryGroup[] = [
  {
    id: 'topic',
    title: 'Topic',
    categories: [
      { slug: 'ai', label: 'AI & Machine Learning', group: 'topic' },
      { slug: 'product', label: 'Product Strategy', group: 'topic' },
      { slug: 'design', label: 'Design & UX', group: 'topic' },
      { slug: 'startups', label: 'Startups & VC', group: 'topic' },
      { slug: 'security', label: 'Security & Privacy', group: 'topic' },
      { slug: 'devtools', label: 'Developer Tools', group: 'topic' },
      { slug: 'cloud', label: 'Cloud & Infra', group: 'topic' },
      { slug: 'open_source', label: 'Open Source', group: 'topic' },
      { slug: 'leadership', label: 'Leadership', group: 'topic' },
      { slug: 'productivity', label: 'Productivity', group: 'topic' },
    ],
  },
  {
    id: 'department',
    title: 'Department',
    categories: [
      { slug: 'engineering', label: 'Engineering', group: 'department' },
      { slug: 'design_dept', label: 'Design', group: 'department' },
      {
        slug: 'product_mgmt',
        label: 'Product Management',
        group: 'department',
      },
      { slug: 'marketing', label: 'Marketing', group: 'department' },
      { slug: 'sales', label: 'Sales', group: 'department' },
      { slug: 'operations', label: 'Operations', group: 'department' },
      { slug: 'finance', label: 'Finance', group: 'department' },
      { slug: 'hr', label: 'People & HR', group: 'department' },
      { slug: 'legal', label: 'Legal & Compliance', group: 'department' },
      { slug: 'support', label: 'Customer Support', group: 'department' },
    ],
  },
  {
    id: 'industry',
    title: 'Industry',
    categories: [
      { slug: 'saas', label: 'SaaS & B2B', group: 'industry' },
      { slug: 'fintech', label: 'FinTech', group: 'industry' },
      { slug: 'healthcare', label: 'Healthcare', group: 'industry' },
      { slug: 'ecommerce', label: 'E-Commerce', group: 'industry' },
      { slug: 'edtech', label: 'EdTech', group: 'industry' },
      { slug: 'media', label: 'Media & Publishing', group: 'industry' },
      { slug: 'gaming', label: 'Gaming', group: 'industry' },
      { slug: 'logistics', label: 'Logistics', group: 'industry' },
      { slug: 'energy', label: 'CleanTech & Energy', group: 'industry' },
      { slug: 'hardware', label: 'Hardware & IoT', group: 'industry' },
    ],
  },
  {
    id: 'everyday_life',
    title: 'Everyday life',
    categories: [
      { slug: 'health', label: 'Health & Wellness', group: 'everyday_life' },
      { slug: 'travel', label: 'Travel', group: 'everyday_life' },
      { slug: 'food', label: 'Food & Cooking', group: 'everyday_life' },
      { slug: 'books', label: 'Books & Reading', group: 'everyday_life' },
      { slug: 'culture', label: 'Culture & Arts', group: 'everyday_life' },
      { slug: 'science', label: 'Science', group: 'everyday_life' },
      { slug: 'sports', label: 'Sports', group: 'everyday_life' },
      {
        slug: 'personal_finance',
        label: 'Personal Finance',
        group: 'everyday_life',
      },
      { slug: 'home', label: 'Home & Living', group: 'everyday_life' },
      { slug: 'technology', label: 'Everyday Tech', group: 'everyday_life' },
    ],
  },
] as const;

export const ALL_FEED_CATEGORIES: readonly FeedCategory[] =
  FEED_CATEGORY_GROUPS.flatMap((g) => g.categories);

const CATEGORY_LABEL_BY_SLUG = new Map<string, string>(
  ALL_FEED_CATEGORIES.map((c) => [c.slug, c.label])
);

export function getFeedCategoryLabel(slug: string): string {
  return CATEGORY_LABEL_BY_SLUG.get(slug) ?? slug;
}
