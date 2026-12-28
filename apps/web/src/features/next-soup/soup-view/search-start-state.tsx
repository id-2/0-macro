import { DOCS_BASE } from '@app/constants/docs-links';
import { t } from '@app/lib/i18n';
import { TOKENS } from '@core/hotkey/tokens';
import EmptyStateNoSearchMatchGraphic from '@design/empty-state-no-search-match.svg';
import { EmptyStatePanel, PillButton } from '@ui';
import { getNormalizedKeyString } from '@ui/components/Hotkey';
import { For, Show } from 'solid-js';
import { searchTypeOperator } from '../core/search-operator-filters';
import { useSearchIndexOptions } from './filters-bar/search/search-facets';
import {
  createSearchFiltersController,
  type SearchIndexId,
} from './filters-bar/search/search-filters-state';
import { useSoupView } from './soup-view-context';

/**
 * What the Search view shows before anything is typed: what it searches, and
 * the kinds of item a search can start from.
 */
export function SearchStartState() {
  const soup = useSoupView();
  const commandMenuKey = () =>
    getNormalizedKeyString({
      token: TOKENS.global.commandMenu,
      showPlus: true,
    });
  return (
    <EmptyStatePanel
      centered
      graphic={EmptyStateNoSearchMatchGraphic}
      title={t('searchResults.startTitle')}
      description={t('searchResults.startDescription')}
      documentationUrl={`${DOCS_BASE}/product/search`}
      documentationLabel={t('searchResults.documentation')}
    >
      <Show when={soup.typedSearch()} fallback={<FilterStarters />}>
        <OperatorStarters />
      </Show>
      <Show when={commandMenuKey()}>
        {(key) => (
          <p class="mt-5 text-xs text-ink-muted">
            {t('searchResults.startCommandMenu', { key: key() })}
          </p>
        )}
      </Show>
    </EmptyStatePanel>
  );
}

/** Starts a search as its `type:` operator, where the field reads operators. */
function OperatorStarters() {
  const soup = useSoupView();
  return (
    <TypeStarters
      onStart={(index) => {
        soup.setSearchText(`${searchTypeOperator(index)} `);
        soup.focusSearchField();
      }}
    />
  );
}

/** Starts a search with the Type filter of the row above the results. */
function FilterStarters() {
  const soup = useSoupView();
  const filters = createSearchFiltersController();
  return (
    <TypeStarters
      onStart={(index) => {
        filters.setType(index);
        soup.focusSearchField();
      }}
    />
  );
}

function TypeStarters(props: { onStart: (index: SearchIndexId) => void }) {
  const options = useSearchIndexOptions();
  return (
    <div
      role="group"
      aria-label={t('searchResults.startTypes')}
      class="flex flex-wrap justify-center gap-2"
    >
      <For each={options()}>
        {(option) => (
          <PillButton
            tone="subtle"
            icon={option.icon}
            onClick={() => props.onStart(option.value)}
          >
            {option.label}
          </PillButton>
        )}
      </For>
    </div>
  );
}
