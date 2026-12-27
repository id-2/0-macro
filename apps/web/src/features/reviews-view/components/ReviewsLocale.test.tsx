import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { EMPTY_REVIEWS_FILTERS } from '../reviews-types';
import { ReviewsFilterDrawer } from './ReviewsControls';
import { ReviewsEmptyState } from './ReviewsEmptyState';
import { getReviewsStatusTabs } from './ReviewsStatusTabs';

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
      Option: (props: { children: unknown }) => (
        <div>{props.children as never}</div>
      ),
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
    Option: (props: { children: unknown }) => (
      <div>{props.children as never}</div>
    ),
  },
}));

vi.mock('@ui', () => ({
  ButtonGroup: {
    Button: (props: { children: unknown }) => (
      <button>{props.children as never}</button>
    ),
  },
  EmptyStatePanel: (props: {
    title: string;
    description: string;
    primaryAction?: { label: string; onClick: () => void };
  }) => (
    <section>
      <h1>{props.title}</h1>
      <p>{props.description}</p>
      <button onClick={() => props.primaryAction?.onClick()}>
        {props.primaryAction?.label}
      </button>
    </section>
  ),
  Tabs: () => null,
}));

vi.mock('@kobalte/core/accordion', () => ({
  Accordion: (props: { children: unknown }) => (
    <div>{props.children as never}</div>
  ),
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
      onConnectGithub={() => {}}
      onRetryGithub={() => {}}
    />
  ));

  expect(screen.getByText(/pull requests you authored/)).toBeTruthy();

  setInterfaceLanguage('ru');
  expect(screen.getByText(/запросы на слияние, созданные вами/)).toBeTruthy();
});

it.each([
  ['involving', 'unlinked', 'Подключить GitHub', false],
  ['all', 'unlinked', 'Подключить GitHub', false],
  ['authored', 'reauthentication_required', 'Подключить GitHub заново', true],
] as const)(
  'asks to connect GitHub in %s while the account is %s',
  (scope, status, label, reconnect) => {
    setInterfaceLanguage('ru');
    const connect = vi.fn();
    render(() => (
      <ReviewsEmptyState
        scope={scope}
        search=""
        hasFilters={false}
        hasAuthorIdentity={false}
        githubAccountStatus={status}
        onClearSearch={() => {}}
        onClearFilters={() => {}}
        onConnectGithub={connect}
        onRetryGithub={() => {}}
      />
    ));

    screen.getByRole('button', { name: label }).click();
    expect(connect).toHaveBeenCalledWith(reconnect);
  }
);

it('says there are none only once the account is linked', () => {
  setInterfaceLanguage('ru');
  render(() => (
    <ReviewsEmptyState
      scope="involving"
      search=""
      hasFilters={false}
      hasAuthorIdentity
      githubAccountStatus="linked"
      onClearSearch={() => {}}
      onClearFilters={() => {}}
      onConnectGithub={() => {}}
      onRetryGithub={() => {}}
    />
  ));

  expect(
    screen.getByText('Нет запросов на слияние с вашим участием')
  ).toBeTruthy();
});
