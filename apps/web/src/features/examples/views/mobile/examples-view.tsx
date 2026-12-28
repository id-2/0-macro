import { t } from '@app/lib/i18n';
import { MobileHeader } from '@components/app/mobile-header/mobile-header';
import { Button } from '@ui';
import { Show } from 'solid-js';
import type { ExamplesScreen } from '../../primitives/examples-screen';
import { ExampleDetail } from '../shared/example-detail';
import {
  ExampleCategoryTabs,
  ExampleSearchField,
} from '../shared/example-filters';
import { ExampleList } from '../shared/example-list';

/** Touch: one column. Back from an example comes from the shell's header. */
export function MobileExamplesView(props: { screen: ExamplesScreen }) {
  return (
    <div class="flex h-full min-h-0 flex-col pt-(--mobile-content-inset-top)">
      <MobileHeader>
        <MobileHeader.Title
          label={props.screen.opened()?.title ?? t('examples.title')}
        />
      </MobileHeader>
      <main class="min-h-0 flex-1 overflow-y-auto px-4 py-3 pb-[calc(var(--safe-bottom,0px)+96px)]">
        <Show
          when={props.screen.openedId()}
          fallback={
            <div class="flex flex-col gap-3">
              <h1 class="sr-only">{t('examples.title')}</h1>
              <ExampleSearchField screen={props.screen} />
              <ExampleCategoryTabs screen={props.screen} />
              <ExampleList screen={props.screen} />
            </div>
          }
        >
          <div class="flex flex-col gap-4">
            <ExampleDetail screen={props.screen} />
            {/* An example opened from a link has no catalog behind Back. */}
            <Show when={props.screen.opened()}>
              <Button
                variant="secondary"
                size="md"
                class="self-center touch:h-11"
                onClick={() => props.screen.openCatalog()}
              >
                {t('examples.allExamples')}
              </Button>
            </Show>
          </div>
        </Show>
      </main>
    </div>
  );
}
