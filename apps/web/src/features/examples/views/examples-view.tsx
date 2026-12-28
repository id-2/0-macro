import { t } from '@app/lib/i18n';
import CaretRightIcon from '@icon/system/regular/caret-right.svg';
import { Button } from '@ui';
import { Show } from 'solid-js';
import type { ExamplesScreen } from '../primitives/examples-screen';
import { ExampleDetail } from './shared/example-detail';
import {
  ExampleCategoryTabs,
  ExampleSearchField,
} from './shared/example-filters';
import { ExampleList } from './shared/example-list';

/** Desktop: the catalog with its filter in the header, or one open example. */
export function ExamplesView(props: { screen: ExamplesScreen }) {
  return (
    <div class="flex h-full min-h-0 flex-col">
      <Show
        when={props.screen.openedId()}
        fallback={
          <>
            <header class="flex shrink-0 flex-wrap items-center gap-3 border-b border-edge-muted px-4 py-3">
              <h1 class="text-base font-semibold text-ink">
                {t('examples.title')}
              </h1>
              <ExampleCategoryTabs screen={props.screen} />
              <div class="ml-auto w-64 max-w-full">
                <ExampleSearchField screen={props.screen} />
              </div>
            </header>
            <main class="min-h-0 flex-1 overflow-y-auto px-4 py-4">
              <ExampleList screen={props.screen} />
            </main>
          </>
        }
      >
        <header class="flex shrink-0 items-center gap-1 border-b border-edge-muted px-4 py-3">
          <nav
            aria-label={t('examples.breadcrumbLabel')}
            class="flex min-w-0 items-center gap-1 text-sm"
          >
            <Button
              variant="ghost"
              size="sm"
              onClick={() => props.screen.openCatalog()}
            >
              {t('examples.title')}
            </Button>
            <Show when={props.screen.opened()}>
              {(example) => (
                <>
                  <CaretRightIcon
                    class="size-3 shrink-0 text-ink-extra-muted"
                    aria-hidden="true"
                  />
                  <span
                    aria-current="page"
                    class="truncate px-1 font-semibold text-ink"
                  >
                    {example().title}
                  </span>
                </>
              )}
            </Show>
          </nav>
        </header>
        <main class="min-h-0 flex-1 overflow-y-auto px-4 py-6">
          <ExampleDetail screen={props.screen} />
        </main>
      </Show>
    </div>
  );
}
