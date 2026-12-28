import { createSignal, For, Show } from 'solid-js';
import {
  blankToNull,
  CATEGORY_GROUP_LABELS,
  categoryName,
  type FeedCategoryRow,
  feedCommand,
} from './model';
import {
  CheckField,
  ChoiceField,
  FeedAction,
  type OnDone,
  TextField,
} from './parts';

type CategoryForm = {
  revision?: number;
  slug: string;
  group: string;
  labelRu: string;
  labelEn: string;
  active: boolean;
  position: string;
};

const MAX_POSITION = 10_000;

function categoryProblem(form: CategoryForm): string | undefined {
  if (!/^[a-z0-9_]{1,48}$/.test(form.slug))
    return 'Код: латинские строчные буквы, цифры и «_», до 48 символов';
  if (form.revision === undefined && !form.labelRu.trim())
    return 'Введите название по-русски';
  const position = Number(form.position);
  if (
    !form.position.trim() ||
    !Number.isInteger(position) ||
    position < 0 ||
    position > MAX_POSITION
  )
    return `Место — целое число от 0 до ${MAX_POSITION}`;
  return undefined;
}

/** The topics readers filter by, their names and their order. */
export function FeedCategories(props: {
  categories: readonly FeedCategoryRow[];
  onDone: OnDone;
}) {
  const [form, setForm] = createSignal<CategoryForm>();
  const edit = (field: Partial<CategoryForm>) =>
    setForm((current) => current && { ...current, ...field });
  const groups = () =>
    Object.entries(CATEGORY_GROUP_LABELS)
      .map(([group, label]) => ({
        label,
        rows: props.categories.filter((row) => row.group === group),
      }))
      .filter(({ rows }) => rows.length > 0);
  const isOpen = (slug: string) =>
    form()?.revision !== undefined && form()?.slug === slug;

  return (
    <div class="owner-split">
      <div class="owner-list">
        <button
          type="button"
          class="owner-btn owner-btn-primary"
          onClick={() =>
            setForm({
              slug: '',
              group: 'topic',
              labelRu: '',
              labelEn: '',
              active: true,
              position: '0',
            })
          }
        >
          Новая категория
        </button>
        <For each={groups()}>
          {(group) => (
            <section>
              <h3>{group.label}</h3>
              <For each={group.rows}>
                {(row) => (
                  <button
                    type="button"
                    class={`owner-row ${isOpen(row.slug) ? 'owner-row-selected' : ''}`}
                    style={{ width: '100%', 'text-align': 'start' }}
                    aria-current={isOpen(row.slug) ? 'true' : undefined}
                    onClick={() =>
                      setForm({
                        revision: row.revision,
                        slug: row.slug,
                        group: row.group,
                        labelRu: row.label_ru ?? '',
                        labelEn: row.label_en ?? '',
                        active: row.active,
                        position: String(row.position),
                      })
                    }
                  >
                    <div>{categoryName(row.slug, props.categories)}</div>
                    <div class="owner-note">
                      Место {row.position} · записей: {row.posts}
                      {row.active ? '' : ' · отключена'}
                    </div>
                  </button>
                )}
              </For>
            </section>
          )}
        </For>
      </div>
      <Show when={form()}>
        {(category) => (
          <section class="owner-card" aria-label="Категория">
            <div class="owner-form">
              <TextField
                label="Код"
                value={category().slug}
                disabled={category().revision !== undefined}
                hint="Постоянный: после создания не меняется."
                onInput={(slug) => edit({ slug })}
              />
              <TextField
                label="Название по-русски"
                value={category().labelRu}
                hint={
                  category().revision === undefined
                    ? undefined
                    : 'Пустое поле оставляет встроенное название.'
                }
                onInput={(labelRu) => edit({ labelRu })}
              />
              <TextField
                label="Название по-английски"
                value={category().labelEn}
                onInput={(labelEn) => edit({ labelEn })}
              />
              <ChoiceField
                label="Группа"
                value={category().group}
                options={Object.entries(CATEGORY_GROUP_LABELS)}
                onChange={(group) => edit({ group })}
              />
              <TextField
                label="Место в группе"
                type="number"
                value={category().position}
                hint="Меньшее число стоит выше."
                onInput={(position) => edit({ position })}
              />
              <CheckField
                label="Доступна читателям и авторам"
                checked={category().active}
                onChange={(active) => edit({ active })}
              />
            </div>
            <FeedAction
              draft={feedCommand(
                'Сохранить категорию',
                {
                  action: 'save_category',
                  slug: category().slug,
                  expected_revision: category().revision ?? null,
                  group: category().group,
                  label_ru: blankToNull(category().labelRu),
                  label_en: blankToNull(category().labelEn),
                  active: category().active,
                  position: Number(category().position),
                },
                { problem: categoryProblem(category()) }
              )}
              done="Категория сохранена"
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
