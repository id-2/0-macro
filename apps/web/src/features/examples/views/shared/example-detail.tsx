import { t } from '@app/lib/i18n';
import ArrowRightIcon from '@icon/system/regular/arrow-right.svg';
import { Button, EmptyStatePanel } from '@ui';
import { For, Show } from 'solid-js';
import { ExampleIcon } from '../../components/example-icon';
import { ExampleMaterialCard } from '../../components/example-material';
import { sectionLabel } from '../../components/labels';
import type { ExamplesScreen } from '../../primitives/examples-screen';

/** An example's materials, or a way back when the address names none. */
export function ExampleDetail(props: { screen: ExamplesScreen }) {
  return (
    <Show
      when={props.screen.opened()}
      keyed
      fallback={
        <EmptyStatePanel
          centered
          title={t('examples.notFoundTitle')}
          description={t('examples.notFoundDescription')}
          primaryAction={{
            label: t('examples.allExamples'),
            onClick: () => props.screen.openCatalog(),
          }}
        />
      }
    >
      {(example) => (
        <article class="mx-auto flex w-full max-w-3xl flex-col gap-4">
          <header class="flex flex-col gap-3">
            <div class="flex min-w-0 items-start gap-3">
              <span class="mt-1">
                <ExampleIcon id={example.id} />
              </span>
              <div class="flex min-w-0 flex-1 flex-col gap-1">
                <h1 class="text-xl font-semibold text-ink wrap-anywhere">
                  {example.title}
                </h1>
                <p class="text-sm leading-6 text-ink-muted">
                  {example.summary}
                </p>
              </div>
            </div>
            <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
              <Button
                variant="primary"
                size="md"
                class="touch:h-11"
                onClick={() => props.screen.openSection(example)}
              >
                {t('examples.openSection', {
                  section: sectionLabel(example.section),
                })}
                <ArrowRightIcon class="size-4" aria-hidden="true" />
              </Button>
              <p class="min-w-0 flex-1 basis-60 text-xs leading-5 text-ink-muted">
                {t('examples.sampleNotice')}
              </p>
            </div>
          </header>
          <For each={example.materials}>
            {(material) => <ExampleMaterialCard material={material} />}
          </For>
        </article>
      )}
    </Show>
  );
}
