import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ReviewsEmptyState } from './ReviewsEmptyState';
import { ReviewsFilterDrawer } from './ReviewsControls';
import { getReviewsStatusTabs } from './ReviewsStatusTabs';
import { EMPTY_REVIEWS_FILTERS } from '../reviews-types';

vi.mock('@app/components/view-shell', () => ({
  ListFilterDropdown: () => null,
  ListSortDropdown: () => null,
  MobileFilterDrawer: Object.assign(
    (props: { children: unknown; triggerLabel?: string; label?: string }) => (
      <section>
        <button aria-label={props.triggerLabel}>{props.label}</button>
        {props.children as never}
      </section>
    ),
    {
      Section: (props: { children: unknown; label: string }) => (
        <section aria-label={props.label}>{props.children as never}</section>
      ),
      Option: (props: { children: unknown }) => <div>{props.children as never}</div>,
    }
  ),
  useViewControlHotkeys: () => {},
}));

vi.mock('@components/app/mobile/MobileDrawer', () => ({
  MobileDrawer: {
    Label: (props: { children: unknown }) => <h2>{props.children as never}</h2>,
    Section: (props: { children: unknown; label?: string }) => (
      <section aria-label={props.label}>{props.children as never}</section>
    ),
    Option: (props: { children: unknown }) => <div>{props.children as never}</div>,
  },
}));

vi.mock('@ui', () => ({
  ButtonGroup: { Button: (props: { children: unknown }) => <button>{props.children as never}</button> },
  EmptyStatePanel: (props: { title: string; description: string }) => (
    <section>
      <h1>{props.title}</h1>
      <p>{props.description}</p>
    </section>
  ),
  Tabs: () => null,
}));

vi.mock('@kobalte/core/accordion', () => ({
  Accordion: (props: { children: unknown }) => <div>{props.children as never}</div>,
}));

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => {
  cleanup();
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

it('renders review filter choices in the current interface language', () => {
  render(() => (
    <ReviewsFilterDrawer
      sort="recently_updated"
      onSortChange={() => {}}
      repositories={[]}
      authors={[]}
      assignees={[]}
      labels={[]}
      hasGithubIdentity
      selected={EMPTY_REVIEWS_FILTERS}
      onFilterChange={() => {}}
      onClearFilters={() => {}}
    />
  ));

  expect(screen.getByText('Recently updated')).toBeTruthy();
  expect(screen.getByText('An agent session')).toBeTruthy();

  setInterfaceLanguage('ru');
  expect(screen.getByText('Сначала недавно обновлённые')).toBeTruthy();
  expect(screen.getByText('Сессия агента')).toBeTruthy();
});

it('renders review status tabs in the current interface language', () => {
  expect(getReviewsStatusTabs()[0].label).toBe('Open');

  setInterfaceLanguage('ru');
  expect(getReviewsStatusTabs()[0].label).toBe('Открытые');
});

it('renders review identity subjects in the current interface language', () => {
  render(() => (
    <ReviewsEmptyState
      scope="authored"
      search=""
      hasFilters={false}
      hasAuthorIdentity={false}
      githubAccountStatus="linked"
      onClearSearch={() => {}}
      onClearFilters={() => {}}
    />
  ));

  expect(screen.getByText(/pull requests you authored/)).toBeTruthy();

  setInterfaceLanguage('ru');
  expect(screen.getByText(/запросы на слияние, созданные вами/)).toBeTruthy();
});
