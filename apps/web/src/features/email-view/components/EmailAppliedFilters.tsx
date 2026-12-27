import { t } from '@app/lib/i18n';
import XIcon from '@icon/system/regular/x.svg';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
import { useEmailView } from '../email-view-context';
import { useEmailFilters } from '../filters/use-email-filters';

/**
 * Names the filters that narrow the open folder, each with its own way off.
 * A saved view has its own save and reset, so it shows none of this.
 */
export function EmailAppliedFilters() {
  const { savedViewActive, clearFilters } = useEmailView();
  const filters = useEmailFilters();
  const applied = () =>
    savedViewActive()
      ? []
      : filters.groups().flatMap((group) => {
          if (!filters.isGroupActive(group.id)) return [];
          const selected = filters.selectedIds(group.id);
          const names = group.options
            .filter((option) => selected.includes(option.id))
            .map((option) => option.label);
          return names.length > 0
            ? [{ id: group.id, label: group.label, value: names.join(', ') }]
            : [];
        });

  return (
    <Show when={applied().length > 0}>
      <div
        role="group"
        aria-label={t('mailView.appliedFilters')}
        class="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-edge-muted px-4 py-1.5 text-xs"
      >
        <span class="text-ink-muted">{t('mailView.appliedFilters')}</span>
        <For each={applied()}>
          {(filter) => (
            <Button
              variant="outline"
              size="sm"
              class="max-w-full"
              aria-label={t('mailView.removeAppliedFilter', {
                filter: `${filter.label}: ${filter.value}`,
              })}
              onClick={() => filters.setGroupSelection(filter.id, [])}
            >
              <span class="min-w-0 truncate">
                {filter.label}: {filter.value}
              </span>
              <XIcon class="size-3 shrink-0" />
            </Button>
          )}
        </For>
        <Button variant="ghost" size="sm" onClick={clearFilters}>
          {t('viewMenus.clearFilters')}
        </Button>
      </div>
    </Show>
  );
}
