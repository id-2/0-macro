import { createMemo, createSignal, For, Show } from 'solid-js';
import { FEED_CATEGORY_GROUPS } from './feed-categories';

export type FeedCategoriesPageProps = {
  subscribedCategories: readonly string[];
  onToggleCategory: (slug: string) => void;
  onBack?: () => void;
};

export function FeedCategoriesPage(props: FeedCategoriesPageProps) {
  const [query, setQuery] = createSignal('');

  const filteredGroups = createMemo(() => {
    const q = query().trim().toLowerCase();
    return FEED_CATEGORY_GROUPS.map((group) => ({
      ...group,
      categories: q
        ? group.categories.filter(
            (cat) =>
              cat.label.toLowerCase().includes(q) ||
              cat.slug.toLowerCase().includes(q) ||
              group.title.toLowerCase().includes(q)
          )
        : group.categories,
    }));
  });

  return (
    <section
      class="mx-auto max-w-6xl space-y-5 p-6"
      data-testid="feed-categories-page"
    >
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 class="text-xl font-semibold tracking-tight text-foreground">
            Категории ленты
          </h2>
          <p class="text-sm text-muted-foreground">
            Выберите темы, отделы, индустрии и повседневные интересы для своей
            ленты Rox.
          </p>
        </div>

        <Show when={props.onBack}>
          {(onBack) => (
            <button
              type="button"
              class="rounded-md border border-border bg-background px-3 py-1.5 text-sm font-medium hover:bg-muted"
              onClick={onBack()}
            >
              Назад к ленте
            </button>
          )}
        </Show>
      </div>

      <div class="flex flex-wrap items-center gap-3">
        <input
          type="search"
          value={query()}
          placeholder="Поиск категорий..."
          aria-label="Поиск категорий"
          class="w-full max-w-sm rounded-md border border-border bg-background px-3 py-2 text-sm outline-none focus:border-primary"
          onInput={(e) => setQuery(e.currentTarget.value)}
        />
        <span class="text-xs text-muted-foreground tabular-nums">
          Выбрано: {props.subscribedCategories.length}
        </span>
      </div>

      <div class="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-4">
        <For each={filteredGroups()}>
          {(group) => (
            <div
              class="rounded-xl border border-border/80 bg-card p-4"
              data-category-group={group.id}
            >
              <h3 class="mb-3 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {group.title}
              </h3>

              <Show
                when={group.categories.length > 0}
                fallback={
                  <p class="text-xs text-muted-foreground">Нет совпадений</p>
                }
              >
                <ul class="space-y-1.5">
                  <For each={group.categories}>
                    {(cat) => {
                      const checked = () =>
                        props.subscribedCategories.includes(cat.slug);
                      return (
                        <li>
                          <label class="flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm transition-colors hover:bg-muted/60">
                            <input
                              type="checkbox"
                              checked={checked()}
                              class="size-4 rounded border-border accent-primary"
                              onChange={() => props.onToggleCategory(cat.slug)}
                            />
                            <span class="text-foreground/90">{cat.label}</span>
                          </label>
                        </li>
                      );
                    }}
                  </For>
                </ul>
              </Show>
            </div>
          )}
        </For>
      </div>
    </section>
  );
}
