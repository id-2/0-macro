import { createSignal, For, Show } from 'solid-js';
import { OwnerEmpty } from '../OwnerAdmin';
import {
  blankToNull,
  type FeedSourceRow,
  feedCommand,
  newFeedId,
  SOURCE_ROLE_LABELS,
  sourceProblem,
} from './model';
import {
  CheckField,
  ChoiceField,
  FeedAction,
  type OnDone,
  TextField,
} from './parts';

type SourceForm = Pick<FeedSourceRow, 'id' | 'name' | 'description'> & {
  revision?: number;
  role: string;
  url: string;
  active: boolean;
};

/** Who Rox publishes on behalf of, and what each is to the reader. */
export function FeedSources(props: {
  sources: readonly FeedSourceRow[];
  onDone: OnDone;
}) {
  const [form, setForm] = createSignal<SourceForm>();
  const edit = (field: Partial<SourceForm>) =>
    setForm((current) => current && { ...current, ...field });
  const open = (source: FeedSourceRow) =>
    setForm({
      id: source.id,
      revision: source.revision,
      name: source.name,
      role: source.role,
      description: source.description,
      url: source.url ?? '',
      active: source.active,
    });

  return (
    <div class="owner-split">
      <div class="owner-list">
        <button
          type="button"
          class="owner-btn owner-btn-primary"
          onClick={() =>
            setForm({
              id: newFeedId(),
              name: '',
              role: 'external',
              description: '',
              url: '',
              active: true,
            })
          }
        >
          Новый источник
        </button>
        <For
          each={props.sources}
          fallback={<OwnerEmpty label="Источников пока нет" />}
        >
          {(source) => (
            <button
              type="button"
              class={`owner-row ${form()?.id === source.id ? 'owner-row-selected' : ''}`}
              style={{ 'text-align': 'start' }}
              aria-current={form()?.id === source.id ? 'true' : undefined}
              onClick={() => open(source)}
            >
              <div>{source.name}</div>
              <div class="owner-note">
                {SOURCE_ROLE_LABELS[source.role]} · записей: {source.posts}
                {source.active ? '' : ' · отключён'}
              </div>
            </button>
          )}
        </For>
      </div>
      <Show when={form()}>
        {(source) => (
          <section class="owner-card" aria-label="Источник">
            <div class="owner-form">
              <TextField
                label="Название"
                value={source().name}
                onInput={(name) => edit({ name })}
              />
              <ChoiceField
                label="Кем источник приходится читателю"
                value={source().role}
                options={Object.entries(SOURCE_ROLE_LABELS)}
                onChange={(role) => edit({ role })}
              />
              <TextField
                label="Пояснение"
                rows={3}
                value={source().description}
                hint="Показывается читателю при наведении и фокусе на подписи источника. До 500 символов."
                onInput={(description) => edit({ description })}
              />
              <TextField
                label="Сайт"
                type="url"
                value={source().url}
                onInput={(url) => edit({ url })}
              />
              <CheckField
                label="Доступен для новых записей"
                checked={source().active}
                onChange={(active) => edit({ active })}
              />
            </div>
            <p class="owner-note">
              Отключение не скрывает уже вышедшие записи: снимайте их по одной.
            </p>
            <FeedAction
              draft={feedCommand(
                'Сохранить источник',
                {
                  action: 'save_source',
                  source_id: source().id,
                  expected_revision: source().revision ?? null,
                  name: source().name.trim(),
                  role: source().role,
                  description: source().description.trim(),
                  url: blankToNull(source().url),
                  active: source().active,
                },
                { problem: sourceProblem(source().name, source().url) }
              )}
              done="Источник сохранён"
              onDone={(message) => {
                setForm(undefined);
                props.onDone(message);
              }}
            />
          </section>
        )}
      </Show>
    </div>
  );
}
