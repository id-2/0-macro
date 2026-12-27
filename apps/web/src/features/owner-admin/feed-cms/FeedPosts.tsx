import { createSignal, For, Show } from 'solid-js';
import { createStore, produce } from 'solid-js/store';
import { OwnerEmpty } from '../OwnerAdmin';
import { OwnerTime } from '../present';
import {
  categoryName,
  EMPTY_POST,
  FEED_LABELS,
  FEED_STATUSES,
  type FeedCategoryRow,
  type FeedSourceRow,
  newFeedId,
  type PostForm,
  STATUS_LABELS,
} from './model';
import { NewPost, PostCard } from './PostCard';
import { ChoiceField, type OnDone, ReadState, useFeedRead } from './parts';

/** The list of posts with its filters, and the post being edited beside it. */
export function FeedPosts(props: {
  search: string;
  sources: readonly FeedSourceRow[];
  categories: readonly FeedCategoryRow[];
  onDone: OnDone;
}) {
  const [filters, setFilters] = createStore({
    status: '',
    feed: '',
    source_id: '',
    category_slug: '',
  });
  // Where each page began, so that going back needs no second index.
  const [pages, setPages] = createSignal<string[]>([]);
  const [selected, setSelected] = createSignal<string>();
  // Typed text stays with its post while another one is looked at.
  const [forms, setForms] = createStore<Record<string, PostForm>>({});
  const [draftId, setDraftId] = createSignal<string>();

  const query = () => ({
    ...Object.fromEntries(Object.entries(filters).filter(([, value]) => value)),
    ...(props.search.trim() ? { search: props.search.trim() } : {}),
  });
  // A page belongs to the search it was opened under.
  const [pagedFor, setPagedFor] = createSignal('');
  const after = () =>
    pagedFor() === JSON.stringify(query()) ? pages().at(-1) : undefined;
  const result = useFeedRead('items', () => ({
    ...query(),
    ...(after() ? { after: after() } : {}),
  }));
  const items = () => result.data()?.items ?? [];

  const openNext = () => {
    const last = items().at(-1);
    if (!last) return;
    setPages(after() ? [...pages(), last.id] : [last.id]);
    setPagedFor(JSON.stringify(query()));
  };
  const startPost = () => {
    const id = draftId() ?? newFeedId();
    if (!forms[id]) setForms(id, { ...EMPTY_POST });
    setDraftId(id);
    setSelected(id);
  };
  const dropForm = (id: string) =>
    setForms(
      produce((all) => {
        delete all[id];
      })
    );
  const done = (id: string, message: string) => {
    if (draftId() === id) setDraftId(undefined);
    result.refetch();
    props.onDone(message);
  };

  return (
    <div class="owner-stack">
      <div class="owner-form owner-form-grid">
        <ChoiceField
          label="Статус"
          value={filters.status}
          options={[
            ['', 'Любой'],
            ...FEED_STATUSES.map(
              (status) => [status, STATUS_LABELS[status]] as const
            ),
          ]}
          onChange={(value) => setFilters('status', value)}
        />
        <ChoiceField
          label="Лента"
          value={filters.feed}
          options={[['', 'Обе'], ...Object.entries(FEED_LABELS)]}
          onChange={(value) => setFilters('feed', value)}
        />
        <ChoiceField
          label="Источник"
          value={filters.source_id}
          options={[
            ['', 'Любой'],
            ...props.sources.map(({ id, name }) => [id, name] as const),
          ]}
          onChange={(value) => setFilters('source_id', value)}
        />
        <ChoiceField
          label="Категория"
          value={filters.category_slug}
          options={[
            ['', 'Любая'],
            ...props.categories.map(
              ({ slug }) =>
                [slug, categoryName(slug, props.categories)] as const
            ),
          ]}
          onChange={(value) => setFilters('category_slug', value)}
        />
      </div>
      <div class="owner-row-actions owner-actions-inline">
        <button
          type="button"
          class="owner-btn owner-btn-primary"
          onClick={startPost}
        >
          {draftId() ? 'Продолжить новую запись' : 'Новая запись'}
        </button>
        <span class="owner-note">
          Поиск по заголовку и тексту — в строке вверху панели.
        </span>
      </div>
      <div class={`owner-split ${selected() ? 'owner-split-open' : ''}`}>
        <div class="owner-list">
          <ReadState result={result} label="Загружаю записи…">
            <ul class="owner-editor-list owner-stack" aria-label="Записи ленты">
              <For
                each={items()}
                fallback={<OwnerEmpty label="Записей с такими условиями нет" />}
              >
                {(item) => (
                  <li style={{ padding: '0', border: '0' }}>
                    <button
                      type="button"
                      class={`owner-row ${selected() === item.id ? 'owner-row-selected' : ''}`}
                      style={{ width: '100%', 'text-align': 'start' }}
                      aria-current={selected() === item.id ? 'true' : undefined}
                      onClick={() => setSelected(item.id)}
                    >
                      <div style={{ 'overflow-wrap': 'anywhere' }}>
                        {item.title}
                      </div>
                      <div class="owner-note">
                        {STATUS_LABELS[item.status]} · {FEED_LABELS[item.feed]}{' '}
                        · {item.source_name} ·{' '}
                        {categoryName(item.category_slug, props.categories)} ·{' '}
                        <OwnerTime value={item.updated_at} />
                        <Show when={item.rank > 0}>
                          {' '}
                          · закреплена, вес {item.rank}
                        </Show>
                        <Show when={forms[item.id]}>
                          {' '}
                          · есть несохранённые правки
                        </Show>
                      </div>
                    </button>
                  </li>
                )}
              </For>
            </ul>
            <div class="owner-row-actions">
              <Show when={after()}>
                <button
                  type="button"
                  class="owner-btn"
                  onClick={() => setPages(pages().slice(0, -1))}
                >
                  Предыдущие
                </button>
              </Show>
              <Show when={result.data()?.more}>
                <button type="button" class="owner-btn" onClick={openNext}>
                  Следующие
                </button>
              </Show>
            </div>
          </ReadState>
        </div>
        <Show keyed when={selected()}>
          {(id) => (
            <section class="owner-card" aria-label="Запись">
              <button
                type="button"
                class="owner-btn owner-back"
                onClick={() => setSelected(undefined)}
              >
                ← К списку
              </button>
              <Show
                when={draftId() === id && forms[id]}
                fallback={
                  <PostCard
                    itemId={id}
                    form={forms[id]}
                    sources={props.sources}
                    categories={props.categories}
                    onEdit={(form) => setForms(id, form)}
                    onDiscard={() => dropForm(id)}
                    onDone={(message) => done(id, message)}
                  />
                }
              >
                {(form) => (
                  <NewPost
                    itemId={id}
                    form={form()}
                    sources={props.sources}
                    categories={props.categories}
                    onEdit={(next) => setForms(id, next)}
                    onDiscard={() => {
                      setSelected(undefined);
                      setDraftId(undefined);
                      dropForm(id);
                    }}
                    onDone={(message) => {
                      done(id, message);
                      dropForm(id);
                    }}
                  />
                )}
              </Show>
            </section>
          )}
        </Show>
      </div>
    </div>
  );
}
