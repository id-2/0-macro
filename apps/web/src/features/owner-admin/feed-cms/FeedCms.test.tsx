import { chooseSelectOption } from '@app/features/settings/tests/select-helpers';
/** @vitest-environment jsdom */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from '@solidjs/testing-library';
import { afterEach, describe, expect, it } from 'vitest';
import type { OwnerAdminClient, OwnerCommand } from '../client';
import { OwnerAdminProvider } from '../OwnerAdmin';
import { FeedCms } from './FeedCms';
import type {
  FeedCategoryRow,
  FeedCommentRow,
  FeedHistoryRow,
  FeedItemRow,
  FeedSourceRow,
} from './model';
import { categoryName } from './model';

afterEach(cleanup);

const SOURCE: FeedSourceRow = {
  id: 'source-1',
  name: 'Тестовая редакция',
  role: 'rox',
  description: '',
  active: true,
  revision: 1,
  posts: 1,
};
const CATEGORY: FeedCategoryRow = {
  slug: 'ai',
  group: 'topic',
  active: true,
  position: 10,
  revision: 1,
  posts: 1,
};
const POST: FeedItemRow = {
  id: 'post-1',
  feed: 'rox',
  source_id: SOURCE.id,
  source_name: SOURCE.name,
  author_name: SOURCE.name,
  category_slug: 'ai',
  title: 'Первая запись',
  summary: 'Текст первой записи',
  status: 'draft',
  show_in_all: true,
  show_in_own: true,
  rank: 0,
  revision: 3,
  upvotes: 2,
  downvotes: 1,
  views_count: 7,
  updated_at: '2026-12-27T10:00:00Z',
};
const MEMBER_POST: FeedItemRow = {
  ...POST,
  id: 'post-2',
  feed: 'community',
  source_id: null,
  author_name: 'Тестовый участник',
  title: 'Запись участника',
  status: 'published',
};
const HISTORY: FeedHistoryRow[] = [
  {
    revision: 2,
    action: 'create',
    snapshot: { title: 'Прежний заголовок', summary: 'Прежний текст' },
    actor_account_id: 'owner-1',
    created_at: '2026-12-26T10:00:00Z',
  },
];
const COMMENT: FeedCommentRow = {
  id: 'comment-1',
  item_id: POST.id,
  item_title: POST.title,
  author_name: 'Тестовый участник',
  body: 'Спорный комментарий',
  hidden: false,
  created_at: '2026-12-27T11:00:00Z',
};

/** A server that keeps the feed in memory and signs whatever it is shown. */
function openCms() {
  const commands: OwnerCommand[] = [];
  const queries: Record<string, unknown>[] = [];
  const answers: Record<string, (query: Record<string, unknown>) => unknown> = {
    sources: () => ({ sources: [SOURCE] }),
    categories: () => ({ categories: [CATEGORY] }),
    items: () => ({ items: [POST, MEMBER_POST], more: false }),
    item: (query) => ({
      item: query.item_id === MEMBER_POST.id ? MEMBER_POST : POST,
      history: HISTORY,
    }),
    comments: () => ({ comments: [COMMENT], more: false }),
  };
  const client: OwnerAdminClient = {
    fetchSession: async () => ({
      owner_account_id: 'owner-1',
      csrf_token: 'csrf-1',
    }),
    readDomain: async (_ctx, _csrf, _domain, query) => {
      queries.push(query);
      return answers[String(query.view)](query);
    },
    fetchAudit: async () => ({ events: [], next_before: null }),
    previewCommand: async (_ctx, _csrf, command) => {
      commands.push(command);
      throw new Error('Проверка остановлена тестом');
    },
    executeCommand: async () => {
      throw new Error('no command may run in this test');
    },
    downloadExport: async () => ({}),
  };
  render(() => (
    <OwnerAdminProvider client={client} initialSection="feed">
      <FeedCms search="" />
    </OwnerAdminProvider>
  ));
  const lastChange = () => {
    const action = commands.at(-1)?.action;
    return action?.kind === 'change' ? action : undefined;
  };
  return { commands, queries, lastChange };
}

const openPost = async (title: string) => {
  fireEvent.click(await screen.findByRole('button', { name: RegExp(title) }));
  return screen.findByRole('region', { name: 'Запись' });
};
const type = (label: string, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });

describe('feed CMS', () => {
  it('previews a new post while it is typed and saves it as a draft', async () => {
    const cms = openCms();
    fireEvent.click(
      await screen.findByRole('button', { name: 'Новая запись' })
    );
    const save = () =>
      screen.getByRole('button', { name: 'Сохранить черновик' });
    expect(save()).toHaveProperty('disabled', true);

    type('Заголовок', 'Новый заголовок');
    type('Текст', 'Новый текст');
    const card = screen.getByRole('region', { name: 'Запись' });
    chooseSelectOption(within(card).getByLabelText('Источник'), SOURCE.name);
    chooseSelectOption(
      within(card).getByLabelText('Категория'),
      categoryName(CATEGORY.slug, [CATEGORY])
    );
    const preview = screen.getByRole('article', {
      name: 'Предпросмотр записи',
    });
    expect(within(preview).getByText('Новый заголовок')).toBeTruthy();
    expect(within(preview).getByText('Новый текст')).toBeTruthy();

    fireEvent.click(save());
    await screen.findByRole('alert');
    expect(cms.lastChange()).toMatchObject({
      domain: 'feed',
      input: {
        action: 'save_item',
        expected_revision: null,
        source_id: SOURCE.id,
        category_slug: 'ai',
        title: 'Новый заголовок',
        summary: 'Новый текст',
      },
    });
  });

  it('keeps unsaved text while another post is open', async () => {
    openCms();
    await openPost(POST.title);
    await screen.findByDisplayValue(POST.title);
    type('Заголовок', 'Правка без сохранения');
    await openPost(MEMBER_POST.title);
    await screen.findByText(/не переписать/);
    await openPost(POST.title);
    expect(
      await screen.findByDisplayValue('Правка без сохранения')
    ).toBeTruthy();
    expect(screen.getByText(/есть несохранённые правки/)).toBeTruthy();
  });

  it('publishes the revision on screen and can bring earlier text back', async () => {
    const cms = openCms();
    await openPost(POST.title);
    fireEvent.click(
      await screen.findByRole('button', { name: 'Опубликовать' })
    );
    await screen.findByRole('alert');
    expect(cms.lastChange()?.input).toEqual({
      action: 'set_status',
      item_id: POST.id,
      expected_revision: 3,
      status: 'published',
    });

    fireEvent.click(
      screen.getByRole('button', { name: 'Вернуть этот текст', hidden: true })
    );
    await screen.findAllByRole('alert');
    expect(cms.lastChange()?.input).toMatchObject({
      action: 'restore_revision',
      revision: 2,
    });
  });

  it('lets the owner place and unpublish a member post but not rewrite it', async () => {
    const cms = openCms();
    await openPost(MEMBER_POST.title);
    await screen.findByText(/не переписать/);
    expect(screen.queryByLabelText('Заголовок')).toBeNull();
    expect(
      screen.getByRole('button', { name: 'Снять с публикации' })
    ).toBeTruthy();

    fireEvent.click(screen.getByLabelText('Показывать в общей ленте «Все»'));
    type('Вес в порядке', '5');
    fireEvent.click(
      screen.getByRole('button', { name: 'Сохранить видимость и порядок' })
    );
    await screen.findByRole('alert');
    expect(cms.lastChange()?.input).toMatchObject({
      action: 'set_placement',
      item_id: MEMBER_POST.id,
      show_in_all: false,
      show_in_own: true,
      rank: 5,
    });
  });

  it('filters the list and hides a comment', async () => {
    const cms = openCms();
    chooseSelectOption(await screen.findByLabelText('Статус'), 'В архиве');
    await screen.findByRole('button', { name: RegExp(POST.title) });
    expect(cms.queries.at(-1)).toEqual({ view: 'items', status: 'archived' });

    fireEvent.click(screen.getByRole('button', { name: 'Комментарии' }));
    await screen.findByText(COMMENT.body);
    fireEvent.click(screen.getByRole('button', { name: 'Скрыть' }));
    await screen.findByRole('alert');
    expect(cms.lastChange()?.input).toEqual({
      action: 'set_comment_hidden',
      comment_id: COMMENT.id,
      hidden: true,
    });
  });
});
