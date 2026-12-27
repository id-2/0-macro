import { DOCS_BASE } from '@app/constants/docs-links';
import { EMAIL_TAB_LABELS } from '@app/features/email-view/constants';
import { t } from '@app/lib/i18n';
import EmptyStateNoFilterMatchGraphic from '@design/empty-state-no-filter-match.svg';
import EmptyStateNoSearchMatchGraphic from '@design/empty-state-no-search-match.svg';
import { EmptyStatePanel, PillButton } from '@ui';
import { Show } from 'solid-js';
import { searchOperatorKnownNames } from '../core/search-operator-filters';
import { searchedWords, textWithoutOperators } from '../core/search-operators';
import { searchWaitReason } from '../core/search-unmatched';
import {
  apartSearchMessage,
  createSearchEmptyReading,
  unmatchedSearchMessage,
  useOpenMailFolder,
} from './search-empty-reading';
import { searchWaitMessage } from './search-wait-message';
import { useSoupView } from './soup-view-context';

/**
 * What the Search view shows when a typed search lists nothing: what was
 * typed, and why when an operator names nothing, two share no kind of item,
 * or the search waits for a word, with the closest known name as a
 * one-press fix.
 */
export function SearchEmptyState(props: {
  /** Whether filters outside the field narrow the search. */
  filtered?: boolean;
  onClearFilters?: () => void;
}) {
  const soup = useSoupView();
  const { unmatched, fix, unsearchedFolder, apart } = createSearchEmptyReading({
    text: soup.searchText,
    bindings: soup.searchBindings,
    lookup: soup.searchOperatorLookup,
    enabled: soup.typedSearch,
  });

  /** What was typed without its operators, when it has any. */
  const withoutOperators = () => {
    const lookup = soup.searchOperatorLookup();
    return textWithoutOperators(
      soup.searchText(),
      soup.searchBindings(),
      lookup && searchOperatorKnownNames(lookup)
    );
  };

  /** Drops what narrows the search, when something does and a word is left. */
  const clearFilters = () => {
    if (soup.typedSearch()) {
      const typed = withoutOperators();
      if (!typed || searchedWords(typed).length === 0) return undefined;
      return {
        label: t('searchResults.withoutFilters'),
        onClick: () => {
          soup.setSearchText(typed);
          soup.focusSearchField();
        },
      };
    }
    const clear = props.onClearFilters;
    if (!props.filtered || !clear) return undefined;
    return { label: t('searchResults.withoutFilters'), onClick: clear };
  };

  const title = () =>
    soup.searchAwaitingInput() && !unmatched() && !apart()
      ? t('searchResults.waitsTitle')
      : t('searchResults.noResultsFor', { query: soup.searchText().trim() });

  const description = () => {
    const operator = unmatched();
    if (operator) return unmatchedSearchMessage(operator);
    const operators = apart();
    if (operators) return apartSearchMessage(operators);
    if (!soup.searchAwaitingInput())
      return clearFilters()
        ? t('searchResults.filteredHint')
        : t('searchResults.noResultsHint');
    return searchWaitMessage(
      searchWaitReason(
        soup.searchText(),
        soup.searchBindings(),
        soup.searchOperatorLookup()
      )
    );
  };

  const fixAction = () => {
    const found = fix();
    if (!found) return undefined;
    return {
      label: t('searchResults.didYouMean', { name: found.label }),
      onClick: () => {
        soup.setSearchText(found.text);
        soup.focusSearchField();
      },
    };
  };

  const openFolder = useOpenMailFolder();

  return (
    <Show
      when={unsearchedFolder()}
      fallback={
        <EmptyStatePanel
          centered
          graphic={EmptyStateNoSearchMatchGraphic}
          title={title()}
          description={description()}
          primaryAction={fixAction()}
          secondaryAction={clearFilters()}
          documentationUrl={`${DOCS_BASE}/product/search`}
          documentationLabel={t('searchResults.documentation')}
        />
      }
    >
      {(folder) => (
        <EmptyStatePanel
          centered
          graphic={EmptyStateNoSearchMatchGraphic}
          title={t('searchResults.unsearchedFolder', {
            folder: EMAIL_TAB_LABELS[folder()],
          })}
          primaryActionContent={
            <PillButton
              tone="cta"
              onClick={(event) => openFolder(folder(), event)}
            >
              {t('searchResults.openFolder', {
                folder: EMAIL_TAB_LABELS[folder()],
              })}
            </PillButton>
          }
          documentationUrl={`${DOCS_BASE}/product/search`}
          documentationLabel={t('searchResults.documentation')}
        />
      )}
    </Show>
  );
}

/** Search with filters on, no words typed, and nothing that fits them. */
export function SearchFilteredState(props: { onClearFilters?: () => void }) {
  return (
    <EmptyStatePanel
      centered
      graphic={EmptyStateNoFilterMatchGraphic}
      title={t('searchResults.noFilterMatches')}
      description={t('searchResults.noFilterMatchesHint')}
      primaryAction={
        props.onClearFilters && {
          label: t('searchResults.clearFilters'),
          onClick: props.onClearFilters,
        }
      }
    />
  );
}
