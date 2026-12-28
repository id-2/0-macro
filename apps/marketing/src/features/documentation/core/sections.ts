import {
  type DocNavigation,
  type DocPage,
  navigation,
  pages,
} from 'virtual:macro-docs';
import type { SiteIconName } from '../../marketing/core/site-links';

export type DocSection = {
  title: string;
  icon: SiteIconName;
  pages: DocPage[];
};

const bySlug = new Map(pages.map((page) => [page.slug, page]));

function slugs(entries: DocNavigation[]): string[] {
  return entries.flatMap((entry) =>
    typeof entry === 'string' ? [entry] : slugs(entry.pages)
  );
}

/** The menu of the documentation, in the order of apps/docs/docs.json. */
export const sections: readonly DocSection[] = navigation.flatMap((entry) => {
  if (typeof entry === 'string') return [];
  return [
    {
      title: entry.group,
      icon: (entry.icon ?? 'doc') as SiteIconName,
      pages: slugs(entry.pages).flatMap((slug) => bySlug.get(slug) ?? []),
    },
  ];
});

const order = sections.flatMap((section) => section.pages);

export const findPage = (slug: string) => bySlug.get(slug);

export const sectionOf = (slug: string) =>
  sections.find((section) => section.pages.some((page) => page.slug === slug));

/** The pages before and after this one, across section borders. */
export function neighbors(slug: string) {
  const index = order.findIndex((page) => page.slug === slug);
  if (index < 0) return {};
  return { previous: order[index - 1], next: order[index + 1] };
}
