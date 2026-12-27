import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { Show } from 'solid-js';

/**
 * What the pull requests below are narrowed to, in words. It stays above the
 * list and the board, so a view chosen from a card, the sidebar or the filter
 * menu always shows what it did, and one press takes the filters away.
 */
export function ReviewsFilterSummary(props: {
  scope: string;
  /** The status shown, when one narrows the list. */
  status?: string;
  /** Filters past the status. */
  filterCount: number;
  search: string;
  onClear: () => void;
  ref?: (element: HTMLDivElement) => void;
}) {
  const query = () => props.search.trim();
  const text = () =>
    [
      props.scope,
      props.status,
      props.filterCount > 0
        ? t('reviewsView.summaryFilters', { count: props.filterCount })
        : undefined,
      query() ? t('reviewsView.summarySearch', { query: query() }) : undefined,
    ]
      .filter(Boolean)
      .join(' · ');
  return (
    <div
      ref={(element) => props.ref?.(element)}
      tabIndex={-1}
      class="flex min-h-8 shrink-0 items-center gap-2 rounded-md px-4 text-xs text-ink-muted outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-accent"
    >
      <span role="status" class="min-w-0 break-words py-1.5">
        {t('reviewsView.summary', { filters: text() })}
      </span>
      <Show when={props.filterCount > 0 || query()}>
        <Button variant="ghost" size="xs" onClick={props.onClear}>
          {t('reviewsView.clearFilters')}
        </Button>
      </Show>
    </div>
  );
}
