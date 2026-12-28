import { navigation, pages } from 'virtual:macro-docs';
import { expect, it } from 'vitest';
import { findPage, neighbors, sectionOf, sections } from './sections';

it('lists every page of the menu once, with a Russian title', () => {
  const listed = sections.flatMap((section) => section.pages);
  expect(sections).toHaveLength(navigation.length);
  expect(new Set(listed).size).toBe(listed.length);
  for (const page of listed) expect(page.navTitle).toBeTruthy();
  for (const section of sections) {
    expect(section.title).toMatch(/[а-яё]/i);
    expect(section.pages.length).toBeGreaterThan(0);
  }
});

it('finds a page, its section and its neighbors across section borders', () => {
  const [first, second] = sections;
  const last = first.pages.at(-1)!;
  expect(findPage(last.slug)).toBe(last);
  expect(sectionOf(last.slug)).toBe(first);
  expect(neighbors(last.slug).next).toBe(second.pages[0]);
  expect(neighbors(second.pages[0].slug).previous).toBe(last);
  expect(neighbors(first.pages[0].slug).previous).toBeUndefined();
});

it('leaves a page outside the menu without neighbors', () => {
  const listed = new Set(sections.flatMap((section) => section.pages));
  const outside = pages.find((page) => !listed.has(page));
  expect(outside).toBeDefined();
  expect(sectionOf(outside!.slug)).toBeUndefined();
  expect(neighbors(outside!.slug)).toEqual({});
});
