import { feedCategoryLabel } from '@app/features/feed/core/categories';
import { v7 as uuidv7 } from 'uuid';
import type { OwnerReason } from '../client';
import type { CommandDraft } from '../OwnerAdmin';

export const FEED_STATUSES = [
  'draft',
  'published',
  'unpublished',
  'archived',
] as const;
export type FeedStatus = (typeof FEED_STATUSES)[number];

export const STATUS_LABELS: Record<FeedStatus, string> = {
  draft: 'Черновик',
  published: 'Опубликована',
  unpublished: 'Снята с публикации',
  archived: 'В архиве',
};

export const FEED_LABELS = { rox: 'Rox', community: 'Сообщество' } as const;

export const SOURCE_ROLE_LABELS = {
  rox: 'Редакция Rox',
  external: 'Внешнее издание',
  partner: 'Партнёр',
} as const;

export const CATEGORY_GROUP_LABELS = {
  topic: 'Темы',
  department: 'Отделы',
  industry: 'Отрасли',
  everyday_life: 'Повседневное',
} as const;

const HISTORY_LABELS: Record<string, string> = {
  baseline: 'Состояние до первой правки',
  create: 'Создан черновик',
  edit: 'Изменён текст',
  publish: 'Опубликована',
  unpublish: 'Снята с публикации',
  archive: 'Отправлена в архив',
  unarchive: 'Возвращена из архива',
  place: 'Изменены видимость или порядок',
  restore: 'Возвращён прежний текст',
};

export function historyLabel(action: string): string {
  return HISTORY_LABELS[action] ?? action;
}

export type FeedItemRow = {
  id: string;
  feed: keyof typeof FEED_LABELS;
  source_id?: string | null;
  source_name: string;
  author_name: string;
  category_slug: string;
  title: string;
  summary: string;
  url?: string | null;
  media_url?: string | null;
  status: FeedStatus;
  show_in_all: boolean;
  show_in_own: boolean;
  rank: number;
  revision: number;
  upvotes: number;
  downvotes: number;
  views_count: number;
  published_at?: string | null;
  updated_at: string;
};

export type FeedHistoryRow = {
  revision: number;
  action: string;
  /** Holds the text only for Rox's own posts. */
  snapshot: { title?: string | null; summary?: string | null };
  actor_account_id: string;
  created_at: string;
};

export type FeedSourceRow = {
  id: string;
  name: string;
  role: keyof typeof SOURCE_ROLE_LABELS;
  description: string;
  url?: string | null;
  active: boolean;
  revision: number;
  posts: number;
};

export type FeedCategoryRow = {
  slug: string;
  group: keyof typeof CATEGORY_GROUP_LABELS;
  label_ru?: string | null;
  label_en?: string | null;
  active: boolean;
  position: number;
  revision: number;
  posts: number;
};

export type FeedCommentRow = {
  id: string;
  item_id: string;
  item_title: string;
  author_name: string;
  body: string;
  hidden: boolean;
  created_at: string;
};

/** The owner's Russian name of a category, else the app's own one. */
export function categoryName(
  slug: string,
  categories: readonly FeedCategoryRow[]
): string {
  const edited = categories.find((entry) => entry.slug === slug)?.label_ru;
  return edited || feedCategoryLabel(slug);
}

/** What each `view` of the feed domain answers with. */
export type FeedReads = {
  items: { items: FeedItemRow[]; more: boolean };
  item: { item: FeedItemRow; history: FeedHistoryRow[] };
  sources: { sources: FeedSourceRow[] };
  categories: { categories: FeedCategoryRow[] };
  comments: { comments: FeedCommentRow[]; more: boolean };
};

/** The text of a post while it is edited, and the revision it started from. */
export type PostForm = {
  revision?: number;
  sourceId: string;
  category: string;
  title: string;
  summary: string;
  url: string;
  mediaUrl: string;
};

const TITLE_LIMIT = 300;
const TEXT_LIMIT = 5000;
export const MAX_RANK = 1000;

export function newFeedId(): string {
  return uuidv7();
}

export const EMPTY_POST: Readonly<PostForm> = {
  sourceId: '',
  category: '',
  title: '',
  summary: '',
  url: '',
  mediaUrl: '',
};

export function postForm(row: FeedItemRow): PostForm {
  return {
    revision: row.revision,
    sourceId: row.source_id ?? '',
    category: row.category_slug,
    title: row.title,
    summary: row.summary,
    url: row.url ?? '',
    mediaUrl: row.media_url ?? '',
  };
}

export function blankToNull(value: string): string | null {
  return value.trim() || null;
}

/** A command on the feed. `problem` says why it can't be sent yet. */
export function feedCommand(
  label: string,
  input: Record<string, unknown> & { action: string },
  options: { problem?: string; reason?: OwnerReason } = {}
): CommandDraft {
  return {
    label,
    supported: !options.problem,
    unsupportedReason: options.problem,
    command: {
      command_id: '',
      reason: options.reason ?? 'policy_change',
      action: { kind: 'change', domain: 'feed', input },
    },
  };
}

function isWebLink(value: string): boolean {
  return !value.trim() || /^https?:\/\/\S+$/i.test(value.trim());
}

const LINK_PROBLEM = 'Ссылка должна начинаться с https:// или http://';

function postProblem(form: PostForm): string | undefined {
  const title = form.title.trim();
  if (!title) return 'Введите заголовок';
  if ([...title].length > TITLE_LIMIT)
    return `Заголовок длиннее ${TITLE_LIMIT} символов`;
  if ([...form.summary].length > TEXT_LIMIT)
    return `Текст длиннее ${TEXT_LIMIT} символов`;
  if (!form.sourceId) return 'Выберите источник';
  if (!form.category) return 'Выберите категорию';
  if (!isWebLink(form.url) || !isWebLink(form.mediaUrl)) return LINK_PROBLEM;
  return undefined;
}

export function sourceProblem(name: string, url: string): string | undefined {
  if (!name.trim()) return 'Введите название источника';
  return isWebLink(url) ? undefined : LINK_PROBLEM;
}

export function savePost(itemId: string, form: PostForm, changed: boolean) {
  return feedCommand(
    form.revision === undefined ? 'Сохранить черновик' : 'Сохранить текст',
    {
      action: 'save_item',
      item_id: itemId,
      expected_revision: form.revision ?? null,
      source_id: form.sourceId,
      category_slug: form.category,
      title: form.title.trim(),
      summary: form.summary,
      url: blankToNull(form.url),
      media_url: blankToNull(form.mediaUrl),
    },
    {
      problem: changed ? postProblem(form) : 'Текст не изменён',
    }
  );
}
