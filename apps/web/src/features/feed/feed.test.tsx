import { queryClient } from '@queries/client';
import type {
  FeedCategory,
  FeedPost,
  RoxFeedApi,
} from '@queries/rox-feed/rox-feed';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { QueryClientProvider } from '@tanstack/solid-query';
import { createSignal, type JSX, Show } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FeedContextProvider } from './context/feed-context';
import {
  DEFAULT_FEED_SETTINGS,
  migrateLegacyFeedSettings,
  parseFeedSettings,
} from './core/settings';
import { FeedDockPanel } from './FeedDockPanel';
import { FeedWidget } from './FeedWidget';
import { createFeedSession } from './primitives/feed-session';
import { FeedScreen } from './views/feed-screen';

const USER_ID = 'reader';

function post(change: Partial<FeedPost> & { id: string }): FeedPost {
  return {
    sourceType: 'curated',
    sourceName: 'Источник',
    domain: 'example.com',
    categorySlug: 'devtools',
    title: `Запись ${change.id}`,
    summary: 'Полный текст записи',
    url: null,
    mediaUrl: null,
    authorId: null,
    authorName: 'Редактор',
    upvotes: 0,
    downvotes: 0,
    viewsCount: 0,
    publishedAt: '2026-12-20T09:00:00Z',
    sourceRole: 'rox',
    sourceDescription: null,
    sourceUrl: null,
    viewerVote: 0,
    viewerBookmarked: false,
    commentsCount: 0,
    reactions: [],
    ...change,
  } as FeedPost;
}

const ROX_POST = post({ id: 'rox', viewsCount: 1240, upvotes: 5 });
const COMMUNITY_POST = post({
  id: 'community',
  sourceType: 'user',
  sourceName: 'Участница',
  sourceRole: null,
});

const CATEGORIES = [
  { slug: 'devtools', group: 'topic', labelRu: null, labelEn: null },
  { slug: 'sales', group: 'department', labelRu: 'Сбыт', labelEn: null },
] as FeedCategory[];

/** A server that answers from two posts; a test replaces what it checks. */
function fakeApi(change: Partial<RoxFeedApi> = {}) {
  return {
    page: vi.fn(async (_limit, filter) => {
      if (filter.bookmarked) return [];
      if (filter.feed === 'rox') return [ROX_POST];
      if (filter.feed === 'community') return [COMMUNITY_POST];
      return [ROX_POST, COMMUNITY_POST];
    }),
    categories: vi.fn(async () => CATEGORIES),
    comments: vi.fn(async () => []),
    vote: vi.fn(async () => post({ ...ROX_POST, upvotes: 6, viewerVote: 1 })),
    toggleReaction: vi.fn(async () => ROX_POST),
    toggleBookmark: vi.fn(async () => true),
    recordView: vi.fn(async () => 1241),
    createPost: vi.fn(async () => COMMUNITY_POST),
    addComment: vi.fn(async (input) => ({
      id: 'comment',
      itemId: input.itemId,
      authorName: 'Я',
      body: input.body,
      visibility: input.visibility,
      createdAt: '2026-12-21T09:00:00Z',
      isOwnComment: true,
    })),
    ...change,
  } as RoxFeedApi;
}

function show(
  ui: () => JSX.Element,
  api = fakeApi(),
  session = createFeedSession(USER_ID)
) {
  render(() => (
    <QueryClientProvider client={queryClient}>
      <FeedContextProvider
        value={{ userId: () => USER_ID, session: () => session, api }}
      >
        {ui()}
      </FeedContextProvider>
    </QueryClientProvider>
  ));
  return { api, session };
}

const title = (id: string) =>
  screen.findByRole('button', { name: `Запись ${id}` });

beforeEach(() => {
  localStorage.clear();
  queryClient.clear();
});
afterEach(cleanup);

describe('feed page', () => {
  it('shows Rox and the community together, or one of them', async () => {
    show(() => <FeedScreen surface="page" />);
    await title('rox');
    expect(await title('community')).toBeTruthy();
    expect(screen.getByText('Команда Rox')).toBeTruthy();
    expect(screen.getByText('Участник сообщества')).toBeTruthy();

    fireEvent.click(screen.getByRole('radio', { name: 'Сообщество' }));
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Запись rox' })).toBeNull()
    );
    expect(await title('community')).toBeTruthy();
  });

  it('names categories in the interface language and reads views in full', async () => {
    show(() => <FeedScreen surface="page" />);
    const article = (await title('rox')).closest('article')!;
    expect(within(article).getByText('Инструменты разработчика')).toBeTruthy();
    expect(within(article).getByText(/1\s?240 просмотров/)).toBeTruthy();
    expect(article.textContent).not.toContain('👁');
  });

  it('opens a post in place and counts one view however often it is opened', async () => {
    const { api } = show(() => <FeedScreen surface="page" />);
    const button = await title('rox');
    expect(screen.queryByText('Полный текст записи')).toBeNull();
    fireEvent.click(button);
    expect(screen.getByText('Полный текст записи')).toBeTruthy();
    await screen.findByText('Комментариев пока нет');
    fireEvent.click(await title('rox'));
    fireEvent.click(await title('rox'));
    expect(api.recordView).toHaveBeenCalledTimes(1);
  });

  it('adds a plus at once and takes it back when the server refuses', async () => {
    let refuse = (_error: Error) => {};
    const { api } = show(
      () => <FeedScreen surface="page" />,
      fakeApi({
        vote: vi.fn(
          () =>
            new Promise<FeedPost>((_resolve, reject) => {
              refuse = reject;
            })
        ),
      })
    );
    const article = (await title('rox')).closest('article')!;
    const plus = () => within(article).getByRole('button', { name: /^Плюс/ });
    fireEvent.click(plus());
    await waitFor(() =>
      expect(plus().getAttribute('aria-label')).toBe('Плюс: 6 голосов')
    );
    expect(plus().getAttribute('aria-pressed')).toBe('true');
    await waitFor(() => expect(api.vote).toHaveBeenCalledWith('rox', 1));
    refuse(new Error('no'));
    await waitFor(() =>
      expect(plus().getAttribute('aria-label')).toBe('Плюс: 5 голосов')
    );
  });

  it('tells a failed load from an empty feed and loads again', async () => {
    const page = vi
      .fn()
      .mockRejectedValueOnce(new Error('offline'))
      .mockRejectedValueOnce(new Error('offline'))
      .mockResolvedValue([]);
    show(() => <FeedScreen surface="page" />, fakeApi({ page }));
    const alert = await screen.findByRole('alert', {}, { timeout: 15_000 });
    expect(alert.textContent).toContain('Лента не загрузилась');
    fireEvent.click(within(alert).getByRole('button', { name: 'Повторить' }));
    await screen.findByText('Записей пока нет');
    expect(screen.queryByRole('alert')).toBeNull();
  }, 20_000);

  it('filters by category, using the editors’ own name for it', async () => {
    const { api } = show(() => <FeedScreen surface="page" />);
    await title('rox');
    fireEvent.click(screen.getByRole('button', { name: 'Категории' }));
    fireEvent.click(await screen.findByRole('checkbox', { name: 'Сбыт' }));
    fireEvent.click(screen.getByRole('button', { name: 'Категории' }));
    await waitFor(() =>
      expect(api.page).toHaveBeenLastCalledWith(
        20,
        expect.objectContaining({ categorySlugs: ['sales'] }),
        expect.anything()
      )
    );
  });

  it('keeps the text of a post the server did not accept', async () => {
    show(
      () => <FeedScreen surface="page" />,
      fakeApi({ createPost: vi.fn().mockRejectedValue(new Error('no')) })
    );
    await title('rox');
    fireEvent.click(screen.getByRole('button', { name: 'Написать' }));
    const headline = screen.getByRole('textbox', { name: 'Заголовок' });
    fireEvent.input(headline, { target: { value: 'Моя запись' } });
    fireEvent.click(screen.getByRole('button', { name: 'Опубликовать' }));
    await screen.findByText('Запись не опубликована. Текст сохранён.');
    expect((headline as HTMLInputElement).value).toBe('Моя запись');
  });
});

describe('feed on other surfaces', () => {
  it('has one heading in the side panel', async () => {
    const onClose = vi.fn();
    show(() => <FeedDockPanel onClose={onClose} />);
    await title('rox');
    expect(screen.getAllByText('Лента')).toHaveLength(1);
    fireEvent.click(screen.getByRole('button', { name: 'Закрыть ленту' }));
    expect(onClose).toHaveBeenCalled();
  });

  it('keeps the tab, the opened post and an unsent comment between surfaces', async () => {
    const [onPage, setOnPage] = createSignal(false);
    const { session } = show(() => (
      <Show
        when={onPage()}
        fallback={<FeedWidget onOpenFeed={() => setOnPage(true)} />}
      >
        <FeedScreen surface="page" />
      </Show>
    ));
    fireEvent.click(await screen.findByRole('radio', { name: 'Сообщество' }));
    fireEvent.click(
      await screen.findByRole('button', { name: /Запись community/ })
    );

    const comment = await screen.findByRole('textbox', {
      name: 'Напишите комментарий',
    });
    fireEvent.input(comment, { target: { value: 'Черновик' } });
    const tab = screen.getByRole('radio', { name: 'Сообщество' });
    expect((tab as HTMLInputElement).checked).toBe(true);

    setOnPage(false);
    setOnPage(true);
    expect(session.commentDraft('community').body).toBe('Черновик');
    expect(
      (
        (await screen.findByRole('textbox', {
          name: 'Напишите комментарий',
        })) as HTMLTextAreaElement
      ).value
    ).toBe('Черновик');
  });

  it('shows only as many posts as the widget has room for', async () => {
    show(() => <FeedWidget limit={1} onOpenFeed={() => {}} />);
    await screen.findByRole('button', { name: /Запись rox/ });
    expect(
      screen.queryByRole('button', { name: /Запись community/ })
    ).toBeNull();
  });
});

describe('feed settings', () => {
  it('remembers choices for each person', () => {
    const session = createFeedSession(USER_ID);
    session.setTab('community');
    session.toggleCategory('sales');
    expect(createFeedSession(USER_ID).settings).toMatchObject({
      tab: 'community',
      categories: ['sales'],
    });
    expect(createFeedSession('someone-else').settings).toMatchObject(
      DEFAULT_FEED_SETTINGS
    );
  });

  it('takes choices from the first version but not its sample posts', () => {
    const legacy = {
      source: 'community',
      viewMode: 'cards',
      showOnHome: false,
      subscribedCategories: ['ai', 'devtools', 'engineering', 'product'],
      items: [{ id: 'curated-1', upvotes: 142, viewsCount: 2310 }],
    };
    expect(migrateLegacyFeedSettings(JSON.stringify(legacy))).toEqual({
      tab: 'community',
      viewMode: 'cards',
      showOnHome: false,
      categories: [],
    });
    expect(
      migrateLegacyFeedSettings(
        JSON.stringify({ ...legacy, subscribedCategories: ['sales'] })
      )?.categories
    ).toEqual(['sales']);
  });

  it('falls back to defaults for damaged data', () => {
    expect(parseFeedSettings('{')).toBeUndefined();
    expect(parseFeedSettings('{"tab":"x"}')).toEqual(DEFAULT_FEED_SETTINGS);
  });
});
