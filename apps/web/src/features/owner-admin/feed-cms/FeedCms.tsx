import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { OwnerEmpty } from '../OwnerAdmin';
import { OwnerTime } from '../present';
import { FeedCategories } from './FeedCategories';
import { FeedPosts } from './FeedPosts';
import { FeedSources } from './FeedSources';
import { feedCommand } from './model';
import {
  ChoiceField,
  FeedAction,
  type OnDone,
  ReadState,
  useFeedRead,
} from './parts';

const SCREENS = [
  ['posts', 'Записи'],
  ['sources', 'Источники'],
  ['categories', 'Категории'],
  ['comments', 'Комментарии'],
  ['counters', 'Счётчики'],
] as const;

type Screen = (typeof SCREENS)[number][0];

/** The owner's editing of the news feed: posts, sources, topics, community. */
export function FeedCms(props: { search: string }) {
  const [screen, setScreen] = createSignal<Screen>('posts');
  const [message, setMessage] = createSignal<string>();
  const sources = useFeedRead('sources', () => ({}));
  const categories = useFeedRead('categories', () => ({}));

  const open = (next: Screen) => {
    setMessage(undefined);
    setScreen(next);
  };
  const done: OnDone = (text) => {
    setMessage(text);
    sources.refetch();
    categories.refetch();
  };

  return (
    <section class="owner-section">
      <h2>Новостная лента</h2>
      <p class="owner-note">
        Раздел открыт только владельцам платформы. Каждое изменение
        подтверждается ключом и попадает в журнал. Записи организаций и личные
        комментарии здесь не показываются.
      </p>
      <nav
        aria-label="Разделы новостной ленты"
        class="owner-subnav"
        style={{ 'margin-top': '12px' }}
      >
        <For each={SCREENS}>
          {([name, label]) => (
            <button
              type="button"
              class="owner-nav-item"
              classList={{ 'owner-nav-active': screen() === name }}
              aria-current={screen() === name ? 'true' : undefined}
              onClick={() => open(name)}
            >
              {label}
            </button>
          )}
        </For>
      </nav>
      <div role="status">
        <Show when={message()}>
          <p
            class="owner-status owner-status-ok"
            style={{ 'margin-bottom': '12px' }}
          >
            {message()}
          </p>
        </Show>
      </div>
      <ReadState result={sources} label="Загружаю источники…">
        <ReadState result={categories} label="Загружаю категории…">
          <Switch>
            <Match when={screen() === 'posts'}>
              <FeedPosts
                search={props.search}
                sources={sources.data()?.sources ?? []}
                categories={categories.data()?.categories ?? []}
                onDone={done}
              />
            </Match>
            <Match when={screen() === 'sources'}>
              <FeedSources
                sources={sources.data()?.sources ?? []}
                onDone={done}
              />
            </Match>
            <Match when={screen() === 'categories'}>
              <FeedCategories
                categories={categories.data()?.categories ?? []}
                onDone={done}
              />
            </Match>
            <Match when={screen() === 'comments'}>
              <FeedComments search={props.search} onDone={done} />
            </Match>
            <Match when={screen() === 'counters'}>
              <FeedCounters onDone={done} />
            </Match>
          </Switch>
        </ReadState>
      </ReadState>
    </section>
  );
}

function FeedComments(props: { search: string; onDone: OnDone }) {
  const [shown, setShown] = createSignal('');
  const [pages, setPages] = createSignal<string[]>([]);
  const [pagedFor, setPagedFor] = createSignal('');
  const query = () => ({
    ...(shown() ? { hidden: shown() === 'hidden' } : {}),
    ...(props.search.trim() ? { search: props.search.trim() } : {}),
  });
  const after = () =>
    pagedFor() === JSON.stringify(query()) ? pages().at(-1) : undefined;
  const result = useFeedRead('comments', () => ({
    ...query(),
    ...(after() ? { after: after() } : {}),
  }));
  const comments = () => result.data()?.comments ?? [];
  const openNext = () => {
    const last = comments().at(-1);
    if (!last) return;
    setPages(after() ? [...pages(), last.id] : [last.id]);
    setPagedFor(JSON.stringify(query()));
  };
  return (
    <div class="owner-stack">
      <p class="owner-note">
        Скрытый комментарий не виден читателям и не удаляется: его можно
        вернуть. Записи участников снимаются во вкладке «Записи».
      </p>
      <div class="owner-form owner-form-grid">
        <ChoiceField
          label="Показать"
          value={shown()}
          options={[
            ['', 'Все'],
            ['visible', 'Видимые'],
            ['hidden', 'Скрытые'],
          ]}
          onChange={setShown}
        />
      </div>
      <ReadState result={result} label="Загружаю комментарии…">
        <ul class="owner-editor-list" aria-label="Комментарии">
          <For
            each={comments()}
            fallback={
              <OwnerEmpty label="Комментариев с такими условиями нет" />
            }
          >
            {(comment) => (
              <li>
                <div style={{ 'min-width': '0', flex: '1 1 260px' }}>
                  <div class="owner-note">
                    {comment.author_name} ·{' '}
                    <OwnerTime value={comment.created_at} /> · к записи «
                    {comment.item_title}»{comment.hidden ? ' · скрыт' : ''}
                  </div>
                  <p
                    style={{
                      'white-space': 'pre-wrap',
                      'overflow-wrap': 'anywhere',
                    }}
                  >
                    {comment.body}
                  </p>
                </div>
                <FeedAction
                  draft={feedCommand(
                    comment.hidden ? 'Вернуть' : 'Скрыть',
                    {
                      action: 'set_comment_hidden',
                      comment_id: comment.id,
                      hidden: !comment.hidden,
                    },
                    { reason: 'incident_response' }
                  )}
                  done={
                    comment.hidden
                      ? 'Комментарий возвращён'
                      : 'Комментарий скрыт'
                  }
                  onDone={(message) => {
                    result.refetch();
                    props.onDone(message);
                  }}
                />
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
  );
}

function FeedCounters(props: { onDone: OnDone }) {
  return (
    <div class="owner-card">
      <h3 style={{ 'margin-top': '0' }}>Обнулить счётчики всей ленты</h3>
      <p>
        Просмотры, плюсы, минусы и реакции всех записей, включая записи
        организаций, станут нулевыми. Это нельзя отменить.
      </p>
      <p class="owner-note">
        Кнопки, комментарии и закладки остаются. Счётчики одной записи
        обнуляются в её карточке.
      </p>
      <FeedAction
        draft={feedCommand('Обнулить счётчики всей ленты', {
          action: 'reset_counters',
        })}
        done="Счётчики всей ленты обнулены"
        onDone={props.onDone}
      />
    </div>
  );
}
