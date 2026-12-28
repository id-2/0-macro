import { t } from '@app/lib/i18n';
import { EmptyStatePanel } from '@ui';
import { For, Show } from 'solid-js';
import { ExampleCard } from '../../components/example-card';
import type { ExamplesScreen } from '../../primitives/examples-screen';

/** The catalog's cards, or what to do when the filter matches none. */
export function ExampleList(props: { screen: ExamplesScreen }) {
  return (
    <div class="@container/examples flex min-h-0 flex-col gap-3">
      <p class="text-xs text-ink-muted" role="status">
        {t('examples.shownCount', {
          shown: props.screen.results().length,
          total: props.screen.total(),
        })}
      </p>
      <Show
        when={props.screen.results().length > 0}
        fallback={
          <EmptyStatePanel
            centered
            title={t('examples.emptyTitle')}
            description={t('examples.emptyDescription')}
            primaryAction={{
              label: t('examples.showAll'),
              onClick: () => props.screen.clearFilter(),
            }}
          />
        }
      >
        <ul class="grid grid-cols-1 gap-3 @[640px]/examples:grid-cols-2 @[1000px]/examples:grid-cols-3">
          <For each={props.screen.results()}>
            {(example) => (
              <ExampleCard
                example={example}
                onOpen={() => props.screen.open(example)}
              />
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
