import { t } from '@app/lib/i18n';
import CloseIcon from '@icon/system/regular/x.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, cn } from '@ui';
import { Show } from 'solid-js';

export type ActiveFilter = {
  id: string;
  /** What the filter is about, such as Status. */
  label: string;
  /** The chosen values, already in the interface language. */
  values: readonly string[];
  onRemove: () => void;
};

/**
 * The conditions a list is filtered by, each one removable, with how many
 * results they leave. Renders nothing for an unfiltered list. `count` is left
 * out while the results are still loading.
 */
export function ActiveFilters(props: {
  filters: readonly ActiveFilter[];
  count?: { value: number; hasMore: boolean };
  onClear: () => void;
  class?: string;
}) {
  // A removed chip takes its button with it: hand the keyboard to the next
  // chip, or to the last one left, instead of dropping it on the page.
  let list: HTMLUListElement | undefined;
  const remove = (filter: ActiveFilter) => {
    const buttons = () =>
      Array.from(list?.querySelectorAll<HTMLElement>('[data-remove]') ?? []);
    const index = props.filters.findIndex(({ id }) => id === filter.id);
    const focused = list?.contains(document.activeElement);
    filter.onRemove();
    if (!focused) return;
    queueMicrotask(() => {
      const left = buttons();
      left[Math.min(index, left.length - 1)]?.focus();
    });
  };

  return (
    <Show when={props.filters.length > 0}>
      <section
        aria-label={t('tasksProjects.activeFilters')}
        class={cn(
          'flex min-w-0 shrink-0 flex-wrap items-center gap-1.5 px-4 py-1.5 text-xs text-ink-muted',
          props.class
        )}
      >
        <ul ref={list} class="contents">
          <Key each={props.filters} by="id">
            {(filter) => (
              <li class="flex h-6 min-w-0 max-w-full items-center rounded-full border border-edge-muted pl-2.5">
                <span class="truncate">
                  {filter().values.length
                    ? t('tasksProjects.optionWithValue', {
                        label: filter().label,
                        value: filter().values.join(', '),
                      })
                    : filter().label}
                </span>
                <Button
                  data-remove
                  variant="ghost"
                  size="icon-xs"
                  class="shrink-0"
                  aria-label={t('tasksProjects.removeFilter', {
                    filter: filter().label,
                  })}
                  tooltip={t('tasksProjects.removeFilter', {
                    filter: filter().label,
                  })}
                  onClick={() => remove(filter())}
                >
                  <CloseIcon class="size-3" />
                </Button>
              </li>
            )}
          </Key>
        </ul>
        <Show when={props.filters.length > 1}>
          <Button variant="ghost" size="xs" onClick={() => props.onClear()}>
            {t('viewMenus.clearFilters')}
          </Button>
        </Show>
        <span role="status" class="ml-auto shrink-0 tabular-nums">
          <Show when={props.count}>
            {(count) => (
              // In JSX, so a later count redraws it: the callback runs once.
              <>
                {t(
                  count().hasMore
                    ? 'tasksProjects.resultCountPartial'
                    : 'tasksProjects.resultCount',
                  { count: count().value }
                )}
              </>
            )}
          </Show>
        </span>
      </section>
    </Show>
  );
}
