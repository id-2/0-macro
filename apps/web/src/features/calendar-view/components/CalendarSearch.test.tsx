/** @vitest-environment jsdom */

import type { EntityData, WithSearch } from '@entity';
import type { SearchSoupQueryArgs } from '@queries/soup/search';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { afterEach, expect, it, vi } from 'vitest';
import { CalendarSearch } from './CalendarSearch';

// Resolve the real widgets inside the hoisted barrel mocks, before app startup.
vi.mock('@app/components/view-shell', () =>
  vi.importActual('@app/components/view-shell/SearchBar')
);
vi.mock('@ui', async () => ({
  ...(await vi.importActual('@ui/components/Button')),
  ...(await vi.importActual('@ui/components/Dropdown')),
  ...(await vi.importActual('@ui/components/EmptyStatePanel')),
  ...(await vi.importActual('@ui/components/Hotkey')),
  ...(await vi.importActual('@ui/components/Layer')),
  ...(await vi.importActual('@ui/components/Surface')),
  ...(await vi.importActual('@ui/utils/classname')),
}));

vi.mock('@app/features/calendar/hooks/use-calendar-ui-flag', () => ({
  useCalendarSearchUiFlag: () => () => true,
}));
vi.mock('@app/features/calendar/components/CalendarPagerContext', () => ({
  useCalendarPager: () => ({ activeData: () => undefined }),
}));
vi.mock('@app/features/calendar/components/CalendarViewContext', () => ({
  useCalendarView: () => ({ displaySettings: { timeFormat: '24-hour' } }),
}));
vi.mock('@components/app/split-layout/layoutUtils', () => ({
  useSplitPanelOrThrow: () => ({ splitHotkeyScope: 'global' }),
}));
vi.mock('../calendar-navigation', () => ({ openCalendarView: () => false }));
vi.mock('@queries/calendar/mention-preview', () => ({
  useCalendarMentionPreviewQuery: () => ({ isPending: false }),
  useCalendarSearchPreviewsQuery: () => ({ isSuccess: false }),
}));
vi.mock('@queries/soup/search', () => {
  const matches = [
    {
      type: 'calendar_event',
      id: 'design-review',
      name: 'Design review',
      ownerId: 'rox|viewer@example.com',
      status: 'confirmed',
      isReadOnly: false,
      search: {
        source: 'service',
        nameHighlight: null,
        senderHighlightTerms: null,
        contentHitData: null,
      },
    },
  ] satisfies WithSearch<Extract<EntityData, { type: 'calendar_event' }>>[];

  return {
    useSearchSoupQuery: (args: () => SearchSoupQueryArgs) => ({
      isPending: false,
      isFetching: false,
      get data() {
        return args().body.query === 'design' ? matches : [];
      },
    }),
  };
});

// The closed people filters do not need the account directory or profile cards.
vi.mock('@queries/contacts/use-directory', () => ({
  useContactFilterSource: () => ({
    suggestions: {
      search: () => '',
      setSearch: () => {},
      data: () => undefined,
      loading: () => false,
      error: () => undefined,
    },
    selection: { data: () => undefined },
  }),
}));
vi.mock('@core/component/UserIcon', () => ({ UserIcon: () => null }));

afterEach(cleanup);

it('returns focus from the results on Escape without clearing or reopening search', async () => {
  render(() => (
    <>
      {/* jsdom does not supply a default animation name for popup teardown. */}
      <style>{'[role="dialog"] { animation-name: none; }'}</style>
      <CalendarSearch inline />
    </>
  ));

  const input = screen.getByRole<HTMLInputElement>('searchbox', {
    name: 'Search events',
  });
  input.focus();
  fireEvent.input(input, { target: { value: 'design' } });

  const popup = await screen.findByRole('dialog');
  const result = await within(popup).findByRole('button', {
    name: 'Design review',
  });
  result.focus();
  expect(document.activeElement).toBe(result);

  fireEvent.keyDown(result, { key: 'Escape' });

  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(input);
  });
  expect(input.value).toBe('design');

  fireEvent.keyDown(input, { key: 'ArrowDown' });

  const reopened = await screen.findByRole('dialog');
  expect(
    within(reopened).getByRole('button', { name: 'Design review' })
  ).toBeTruthy();
});
