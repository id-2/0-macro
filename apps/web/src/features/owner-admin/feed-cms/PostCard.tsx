import { getAllowedHttpUrl } from '@core/util/url';
import { createSignal, For, Show } from 'solid-js';
import { formatCount, OwnerTime } from '../present';
import {
  categoryName,
  type FeedCategoryRow,
  type FeedHistoryRow,
  type FeedItemRow,
  type FeedSourceRow,
  type FeedStatus,
  feedCommand,
  historyLabel,
  MAX_RANK,
  type PostForm,
  postForm,
  SOURCE_ROLE_LABELS,
  STATUS_LABELS,
  savePost,
} from './model';
import {
  CheckField,
  ChoiceField,
  FeedAction,
  type OnDone,
  ReadState,
  TextField,
  useFeedRead,
} from './parts';

type EditorProps = {
  itemId: string;
  sources: readonly FeedSourceRow[];
  categories: readonly FeedCategoryRow[];
  onEdit: (form: PostForm) => void;
  onDiscard: () => void;
  onDone: OnDone;
};

const FORM_FIELDS = [
  'sourceId',
  'category',
  'title',
  'summary',
  'url',
  'mediaUrl',
] as const satisfies readonly (keyof PostForm)[];

/** A post that is not on the server yet. */
export function NewPost(props: EditorProps & { form: PostForm }) {
  return (
    <div class="owner-stack">
      <div class="owner-card-head">
        <h3>Новая запись</h3>
        <button type="button" class="owner-btn" onClick={props.onDiscard}>
          Отказаться
        </button>
      </div>
      <p class="owner-note">
        Запись сохранится черновиком в ленте Rox. Читатели увидят её только
        после публикации.
      </p>
      <PostFields {...props} />
      <FeedAction
        draft={savePost(props.itemId, props.form, true)}
        done="Черновик сохранён"
        onDone={props.onDone}
      />
      <PostPreview {...props} />
    </div>
  );
}

/** Everything the owner can do with a stored post. */
export function PostCard(props: EditorProps & { form?: PostForm }) {
  const result = useFeedRead('item', () => ({ item_id: props.itemId }));
  const done = (message: string) => {
    result.refetch();
    props.onDone(message);
  };
  return (
    <ReadState result={result} label="Загружаю запись…">
      <Show when={result.data()}>
        {(data) => {
          const item = () => data().item;
          const stored = () => postForm(item());
          const form = () => props.form ?? stored();
          const changed = () =>
            FORM_FIELDS.some((field) => form()[field] !== stored()[field]);
          const stale = () => form().revision !== item().revision;
          return (
            <div class="owner-stack">
              <PostHead item={item()} />
              <PostStatus item={item()} onDone={done} />
              <PostPlacement item={item()} onDone={done} />
              <Show
                when={item().feed === 'rox'}
                fallback={
                  <section class="owner-stack">
                    <h3>Текст автора</h3>
                    <p class="owner-note">
                      Запись принадлежит участнику сообщества: её можно снять
                      или скрыть из ленты, но не переписать.
                    </p>
                    <PostPreview
                      form={stored()}
                      sources={props.sources}
                      categories={props.categories}
                      author={item().author_name || item().source_name}
                    />
                  </section>
                }
              >
                <section class="owner-stack">
                  <h3>Текст</h3>
                  <Show when={item().status === 'published'}>
                    <p class="owner-note">
                      Запись опубликована: сохранённый текст сразу увидят
                      читатели.
                    </p>
                  </Show>
                  <Show when={props.form && stale()}>
                    <p role="alert" class="owner-status owner-status-error">
                      Запись изменилась, пока вы её правили. Скопируйте нужное и
                      отбросьте правки, чтобы продолжить с новой версии.
                    </p>
                  </Show>
                  <PostFields {...props} form={form()} />
                  <Show when={props.form}>
                    <div class="owner-row-actions owner-actions-inline">
                      <button
                        type="button"
                        class="owner-btn"
                        onClick={props.onDiscard}
                      >
                        Отбросить правки
                      </button>
                    </div>
                  </Show>
                  <FeedAction
                    draft={savePost(props.itemId, form(), changed())}
                    done="Текст сохранён"
                    onDone={(message) => {
                      props.onDiscard();
                      done(message);
                    }}
                  />
                  <PostPreview
                    form={form()}
                    sources={props.sources}
                    categories={props.categories}
                  />
                </section>
              </Show>
              <PostCounters item={item()} onDone={done} />
              <PostHistory
                item={item()}
                history={data().history}
                onDone={done}
              />
            </div>
          );
        }}
      </Show>
    </ReadState>
  );
}

function PostHead(props: { item: FeedItemRow }) {
  return (
    <div class="owner-card-head">
      <h3 style={{ 'overflow-wrap': 'anywhere' }}>{props.item.title}</h3>
      <span
        class={`owner-badge ${props.item.status === 'published' ? 'owner-badge-ok' : 'owner-badge-warn'}`}
      >
        {STATUS_LABELS[props.item.status]}
      </span>
    </div>
  );
}

/** Where a post can go from each status, in the words of the button. */
const NEXT_STATUSES: Record<
  FeedStatus,
  readonly { status: FeedStatus; label: string; done: string }[]
> = {
  draft: [
    { status: 'published', label: 'Опубликовать', done: 'Опубликовано' },
    { status: 'archived', label: 'В архив', done: 'Запись в архиве' },
  ],
  published: [
    {
      status: 'unpublished',
      label: 'Снять с публикации',
      done: 'Запись снята с публикации',
    },
    { status: 'archived', label: 'В архив', done: 'Запись в архиве' },
  ],
  unpublished: [
    {
      status: 'published',
      label: 'Опубликовать снова',
      done: 'Опубликовано',
    },
    { status: 'archived', label: 'В архив', done: 'Запись в архиве' },
  ],
  archived: [
    {
      status: 'unpublished',
      label: 'Вернуть из архива',
      done: 'Запись возвращена, читатели её пока не видят',
    },
  ],
};

function PostStatus(props: { item: FeedItemRow; onDone: OnDone }) {
  return (
    <section class="owner-stack">
      <h3>Публикация</h3>
      <Show when={props.item.published_at}>
        {(at) => (
          <p class="owner-note">
            Вышла <OwnerTime value={at()} />
          </p>
        )}
      </Show>
      <div class="owner-row-actions owner-actions-inline">
        <For each={NEXT_STATUSES[props.item.status]}>
          {(next) => (
            <FeedAction
              draft={feedCommand(next.label, {
                action: 'set_status',
                item_id: props.item.id,
                expected_revision: props.item.revision,
                status: next.status,
              })}
              done={next.done}
              onDone={props.onDone}
            />
          )}
        </For>
      </div>
    </section>
  );
}

function PostPlacement(props: { item: FeedItemRow; onDone: OnDone }) {
  const [edited, setEdited] = createSignal<{
    all: boolean;
    own: boolean;
    rank: string;
  }>();
  const place = () =>
    edited() ?? {
      all: props.item.show_in_all,
      own: props.item.show_in_own,
      rank: String(props.item.rank),
    };
  const rank = () => Number(place().rank);
  const problem = () => {
    if (
      !place().rank.trim() ||
      !Number.isInteger(rank()) ||
      rank() < 0 ||
      rank() > MAX_RANK
    )
      return `Вес — целое число от 0 до ${MAX_RANK}`;
    const same =
      place().all === props.item.show_in_all &&
      place().own === props.item.show_in_own &&
      rank() === props.item.rank;
    return same ? 'Видимость и порядок не изменены' : undefined;
  };
  return (
    <section class="owner-stack">
      <h3>Видимость и порядок</h3>
      <div class="owner-form">
        <CheckField
          label="Показывать в общей ленте «Все»"
          checked={place().all}
          onChange={(all) => setEdited({ ...place(), all })}
        />
        <CheckField
          label={
            props.item.feed === 'rox'
              ? 'Показывать во вкладке «Rox»'
              : 'Показывать во вкладке «Сообщество»'
          }
          checked={place().own}
          onChange={(own) => setEdited({ ...place(), own })}
        />
        <TextField
          label="Вес в порядке"
          type="number"
          value={place().rank}
          hint={`0 — обычный порядок по дате. Чем больше вес (до ${MAX_RANK}), тем выше запись.`}
          onInput={(value) => setEdited({ ...place(), rank: value })}
        />
      </div>
      <FeedAction
        draft={feedCommand(
          'Сохранить видимость и порядок',
          {
            action: 'set_placement',
            item_id: props.item.id,
            expected_revision: props.item.revision,
            show_in_all: place().all,
            show_in_own: place().own,
            rank: rank(),
          },
          { problem: problem() }
        )}
        done="Видимость и порядок сохранены"
        onDone={(message) => {
          setEdited(undefined);
          props.onDone(message);
        }}
      />
    </section>
  );
}

function PostFields(props: EditorProps & { form: PostForm }) {
  const edit = (field: Partial<PostForm>) =>
    props.onEdit({ ...props.form, ...field });
  // A retired source or category stays selectable only where it is in use.
  const sources = () =>
    props.sources.filter(
      ({ id, active }) => active || id === props.form.sourceId
    );
  const categories = () =>
    props.categories.filter(
      ({ slug, active }) => active || slug === props.form.category
    );
  return (
    <div class="owner-form">
      <TextField
        label="Заголовок"
        value={props.form.title}
        onInput={(title) => edit({ title })}
      />
      <TextField
        label="Текст"
        rows={8}
        value={props.form.summary}
        onInput={(summary) => edit({ summary })}
      />
      <div class="owner-form owner-form-grid">
        <ChoiceField
          label="Источник"
          value={props.form.sourceId}
          options={[
            ['', 'Выберите источник'],
            ...sources().map(({ id, name }) => [id, name] as const),
          ]}
          onChange={(sourceId) => edit({ sourceId })}
        />
        <ChoiceField
          label="Категория"
          value={props.form.category}
          options={[
            ['', 'Выберите категорию'],
            ...categories().map(
              ({ slug }) =>
                [slug, categoryName(slug, props.categories)] as const
            ),
          ]}
          onChange={(category) => edit({ category })}
        />
      </div>
      <TextField
        label="Ссылка на материал"
        type="url"
        value={props.form.url}
        onInput={(url) => edit({ url })}
      />
      <TextField
        label="Ссылка на изображение"
        type="url"
        value={props.form.mediaUrl}
        onInput={(mediaUrl) => edit({ mediaUrl })}
      />
    </div>
  );
}

/** The post as a reader sees it opened, before anything is sent. */
function PostPreview(props: {
  form: PostForm;
  sources: readonly FeedSourceRow[];
  categories: readonly FeedCategoryRow[];
  author?: string;
}) {
  const source = () =>
    props.sources.find(({ id }) => id === props.form.sourceId);
  const role = () => {
    const known = source();
    return known && SOURCE_ROLE_LABELS[known.role];
  };
  const byline = () =>
    [
      props.author ?? source()?.name ?? 'Источник не выбран',
      props.author ? 'Участник сообщества' : role(),
      props.form.category
        ? categoryName(props.form.category, props.categories)
        : 'Категория не выбрана',
    ].filter(Boolean);
  const link = () => getAllowedHttpUrl(props.form.url);
  return (
    <article class="owner-preview" aria-label="Предпросмотр записи">
      <div class="owner-note">Так запись увидит читатель</div>
      <div style={{ 'overflow-wrap': 'anywhere', 'margin-top': '6px' }}>
        {props.form.title.trim() || 'Без заголовка'}
      </div>
      <div class="owner-note">{byline().join(' · ')}</div>
      <Show when={props.form.summary.trim()}>
        <p style={{ 'white-space': 'pre-wrap', 'overflow-wrap': 'anywhere' }}>
          {props.form.summary}
        </p>
      </Show>
      <Show when={getAllowedHttpUrl(props.form.mediaUrl)}>
        {(url) => (
          <img
            src={url()}
            alt=""
            loading="lazy"
            referrerpolicy="no-referrer"
            style={{ 'max-width': '100%', 'max-height': '240px' }}
          />
        )}
      </Show>
      <Show when={link()}>
        {(url) => (
          <div class="owner-note">Читать на {new URL(url()).hostname}</div>
        )}
      </Show>
    </article>
  );
}

function PostCounters(props: { item: FeedItemRow; onDone: OnDone }) {
  return (
    <section class="owner-stack">
      <h3>Счётчики</h3>
      <p>
        Просмотры: {formatCount(props.item.views_count)} · плюсы:{' '}
        {formatCount(props.item.upvotes)} · минусы:{' '}
        {formatCount(props.item.downvotes)}
      </p>
      <p class="owner-note">
        Обнуление стирает просмотры, голоса и реакции этой записи без возврата.
        Кнопки, комментарии и закладки остаются.
      </p>
      <FeedAction
        draft={feedCommand('Обнулить счётчики записи', {
          action: 'reset_counters',
          item_id: props.item.id,
        })}
        done="Счётчики записи обнулены"
        onDone={props.onDone}
      />
    </section>
  );
}

function PostHistory(props: {
  item: FeedItemRow;
  history: readonly FeedHistoryRow[];
  onDone: OnDone;
}) {
  return (
    <details>
      <summary>История изменений ({props.history.length})</summary>
      <Show
        when={props.history.length > 0}
        fallback={<p class="owner-note">Изменений через панель ещё не было</p>}
      >
        <ol class="owner-editor-list">
          <For each={props.history}>
            {(entry) => (
              <li>
                <div style={{ 'min-width': '0' }}>
                  <div>
                    Версия {entry.revision}: {historyLabel(entry.action)}
                  </div>
                  <div class="owner-note">
                    <OwnerTime value={entry.created_at} /> · учётная запись{' '}
                    {entry.actor_account_id}
                  </div>
                  <Show when={entry.snapshot.title}>
                    <details>
                      <summary>{entry.snapshot.title}</summary>
                      <p style={{ 'white-space': 'pre-wrap' }}>
                        {entry.snapshot.summary || 'Без текста'}
                      </p>
                    </details>
                  </Show>
                </div>
                <Show
                  when={
                    entry.snapshot.title &&
                    entry.revision !== props.item.revision
                  }
                >
                  <FeedAction
                    draft={feedCommand('Вернуть этот текст', {
                      action: 'restore_revision',
                      item_id: props.item.id,
                      expected_revision: props.item.revision,
                      revision: entry.revision,
                    })}
                    done={`Возвращён текст версии ${entry.revision}`}
                    onDone={props.onDone}
                  />
                </Show>
              </li>
            )}
          </For>
        </ol>
      </Show>
    </details>
  );
}
