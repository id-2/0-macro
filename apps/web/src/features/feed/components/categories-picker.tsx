import { t } from '@app/lib/i18n';
import type { FeedCategory } from '@queries/rox-feed/rox-feed';
import { Button, Checkbox, TextField } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import {
  FEED_CATEGORY_GROUPS,
  feedCategoryGroupLabel,
  feedCategoryLabel,
} from '../core/categories';
import { FeedNotice } from './feed-notice';

/** Choose which topics the feed shows. Nothing chosen shows them all. */
export function CategoriesPicker(props: {
  categories: readonly FeedCategory[];
  chosen: readonly string[];
  onToggle: (slug: string) => void;
  onClear: () => void;
}) {
  const [search, setSearch] = createSignal('');
  const groups = () => {
    const needle = search().trim().toLocaleLowerCase();
    return FEED_CATEGORY_GROUPS.map((group) => ({
      group,
      categories: props.categories
        .filter((category) => category.group === group)
        .map(({ slug }) => ({
          slug,
          label: feedCategoryLabel(slug, props.categories),
        }))
        .filter(({ label }) => label.toLocaleLowerCase().includes(needle)),
    })).filter(({ categories }) => categories.length > 0);
  };

  return (
    <section aria-label={t('feed.categoriesTitle')} class="space-y-4 py-2">
      <div class="flex flex-wrap items-center gap-3">
        <TextField class="max-w-xs" value={search()} onChange={setSearch}>
          <TextField.Input
            aria-label={t('feed.categoriesSearch')}
            size="sm"
            type="search"
            placeholder={t('feed.categoriesSearch')}
          />
        </TextField>
        <p class="text-xs text-ink-muted" role="status">
          {props.chosen.length === 0
            ? t('feed.categoriesAll')
            : t('feed.categoriesChosen', { count: props.chosen.length })}
        </p>
        <Show when={props.chosen.length > 0}>
          <Button variant="ghost" size="sm" onClick={() => props.onClear()}>
            {t('feed.categoriesShowAll')}
          </Button>
        </Show>
      </div>
      <Show
        when={groups().length > 0}
        fallback={<FeedNotice title={t('feed.categoriesNoMatch')} />}
      >
        <div class="grid grid-cols-1 gap-x-6 gap-y-5 @md:grid-cols-2">
          <For each={groups()}>
            {({ group, categories }) => (
              <fieldset class="min-w-0">
                <legend class="mb-1.5 text-xs text-ink-muted">
                  {feedCategoryGroupLabel(group)}
                </legend>
                <div class="flex flex-col gap-1.5">
                  <For each={categories}>
                    {({ slug, label }) => (
                      <Checkbox
                        checked={props.chosen.includes(slug)}
                        onChange={() => props.onToggle(slug)}
                      >
                        <Checkbox.Control />
                        <Checkbox.Label class="text-[13px] text-ink">
                          {label}
                        </Checkbox.Label>
                      </Checkbox>
                    )}
                  </For>
                </div>
              </fieldset>
            )}
          </For>
        </div>
      </Show>
    </section>
  );
}
