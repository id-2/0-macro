import { t } from '@app/lib/i18n';
import { Button, EmptyStatePanel } from '@ui';
import { For, Match, Show, Switch } from 'solid-js';
import { ExtensionTile } from '../../components/extension-tile';
import { errorText } from '../../components/labels';
import type { ExtensionCardModel } from '../../core/card-model';
import { type ExtensionsTab, extensionsPath } from '../../core/route';
import type { BrowseView } from '../../primitives/browse';

/**
 * The results region: tiles, or one of loading, empty, no match and error.
 * The count of results is announced politely after the typing pause (S10).
 */
export function CatalogResults(props: {
  view: BrowseView;
  tab: ExtensionsTab;
  busyPackageId: string | undefined;
  onOpen: (packageId: string) => void;
  onAction: (card: ExtensionCardModel) => void;
  onRetry: () => void;
  /** Grid on wide panes, one column on narrow ones. */
  columns: 'grid' | 'list';
}) {
  const emptyTitle = () => {
    if (props.tab === 'installed') return t('extensions.emptyInstalledTitle');
    if (props.tab === 'updates') return t('extensions.emptyUpdatesTitle');
    return t('extensions.emptyBrowseTitle');
  };
  const count = () => (props.view.t === 'ready' ? props.view.cards.length : 0);
  return (
    <div class="flex min-h-0 flex-col gap-3" data-testid="catalog-results">
      <p aria-live="polite" class="sr-only">
        {props.view.t === 'ready'
          ? t('extensions.resultsCount', { count: count() })
          : ''}
      </p>
      <Switch>
        <Match when={props.view.t === 'loading'}>
          <p role="status" class="p-4 text-sm text-ink-muted">
            {t('extensions.loading')}
          </p>
        </Match>
        <Match when={props.view.t === 'error' && props.view}>
          {(view) => (
            <div role="status" class="flex items-center gap-3 p-4 text-sm">
              <span>
                {t('extensions.loadFailed')} {errorText(view().failure.code)}
              </span>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                onClick={() => props.onRetry()}
              >
                {t('extensions.retry')}
              </Button>
            </div>
          )}
        </Match>
        <Match when={props.view.t === 'empty'}>
          <EmptyStatePanel
            title={emptyTitle()}
            description={
              props.tab === 'installed'
                ? t('extensions.emptyInstalledBody')
                : undefined
            }
          />
        </Match>
        <Match when={props.view.t === 'no-match' && props.view}>
          {(view) => (
            <EmptyStatePanel
              title={t('extensions.emptySearchTitle', { query: view().query })}
            />
          )}
        </Match>
        <Match when={props.view.t === 'ready' && props.view}>
          {(view) => (
            <>
              <Show when={view().failure}>
                <p role="status" class="text-sm text-ink-muted">
                  {t('extensions.refreshFailed')}
                </p>
              </Show>
              <div
                class={
                  props.columns === 'grid'
                    ? 'grid grid-cols-1 gap-3 @[640px]/extensions:grid-cols-2 @[960px]/extensions:grid-cols-3'
                    : 'flex flex-col gap-2'
                }
              >
                <For each={view().cards}>
                  {(card) => (
                    <ExtensionTile
                      card={card}
                      href={extensionsPath(props.tab, card.id)}
                      busy={props.busyPackageId === card.id}
                      onOpen={() => props.onOpen(card.id)}
                      onAction={() => props.onAction(card)}
                    />
                  )}
                </For>
              </div>
            </>
          )}
        </Match>
      </Switch>
    </div>
  );
}
