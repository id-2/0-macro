import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { For } from 'solid-js';
import {
  EDITORIAL_COLLECTIONS,
  type EditorialCollectionId,
} from '../core/collections';

/**
 * Filter chips for the 3 curated editorial collections on Browse.
 * Selecting a collection filters the catalog in place without adding extra tiles.
 */
export function EditorialCollections(props: {
  selected: EditorialCollectionId | undefined;
  onSelect: (collection: EditorialCollectionId | undefined) => void;
}) {
  return (
    <div
      role="group"
      aria-label={t('extensions.collectionsLabel')}
      data-testid="editorial-collections"
      class="mb-3 flex flex-wrap items-center gap-2"
    >
      <Button
        type="button"
        size="sm"
        variant={props.selected === undefined ? 'primary' : 'secondary'}
        aria-pressed={props.selected === undefined}
        onClick={() => props.onSelect(undefined)}
      >
        {t('extensions.collectionAll')}
      </Button>
      <For each={EDITORIAL_COLLECTIONS}>
        {(collection) => {
          const active = () => props.selected === collection.id;
          return (
            <Button
              type="button"
              size="sm"
              variant={active() ? 'primary' : 'secondary'}
              aria-pressed={active()}
              onClick={() =>
                props.onSelect(active() ? undefined : collection.id)
              }
            >
              {t(collection.labelKey)}
            </Button>
          );
        }}
      </For>
    </div>
  );
}
