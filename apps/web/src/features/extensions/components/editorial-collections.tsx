import { t } from '@app/lib/i18n';
import CheckIcon from '@icon/system/regular/check.svg';
import { Button } from '@ui';
import { For, Show } from 'solid-js';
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
      class="mb-3 flex flex-wrap items-center gap-2 touch:-mx-4 touch:flex-nowrap touch:overflow-x-auto touch:px-4 touch:scrollbar-hidden"
    >
      <Button
        type="button"
        size="sm"
        variant="secondary"
        class="shrink-0 aria-pressed:bg-active touch:h-11"
        aria-pressed={props.selected === undefined}
        onClick={() => props.onSelect(undefined)}
      >
        <Show when={props.selected === undefined}>
          <CheckIcon class="size-3.5" />
        </Show>
        {t('extensions.collectionAll')}
      </Button>
      <For each={EDITORIAL_COLLECTIONS}>
        {(collection) => {
          const active = () => props.selected === collection.id;
          return (
            <Button
              type="button"
              size="sm"
              variant="secondary"
              class="shrink-0 aria-pressed:bg-active touch:h-11"
              aria-pressed={active()}
              onClick={() =>
                props.onSelect(active() ? undefined : collection.id)
              }
            >
              <Show when={active()}>
                <CheckIcon class="size-3.5" />
              </Show>
              {t(collection.labelKey)}
            </Button>
          );
        }}
      </For>
    </div>
  );
}
