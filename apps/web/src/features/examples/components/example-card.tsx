import { t } from '@app/lib/i18n';
import { Badge, Card } from '@ui';
import { For } from 'solid-js';
import type { Example } from '../core/catalog';
import { ExampleIcon } from './example-icon';
import { categoryLabel } from './labels';

/** One example in the catalog. Its title's button covers the whole card. */
export function ExampleCard(props: { example: Example; onOpen: () => void }) {
  return (
    <li class="min-w-0">
      <Card
        variant="raised"
        class="h-full gap-3 p-4 transition-colors duration-120 not-touch:hover:bg-hover motion-reduce:transition-none"
        data-example={props.example.id}
      >
        <ExampleIcon id={props.example.id} />
        <div class="flex min-w-0 flex-col gap-1">
          <h2 class="text-sm font-semibold text-ink wrap-anywhere">
            <button
              type="button"
              class="static text-left outline-none after:absolute after:inset-0 after:rounded-xl keyboard:focus-visible:after:ring-2 keyboard:focus-visible:after:ring-edge-focus"
              onClick={() => props.onOpen()}
            >
              {props.example.title}
            </button>
          </h2>
          <p class="text-[13px] leading-5 text-ink-muted wrap-anywhere">
            {props.example.summary}
          </p>
        </div>
        <div class="mt-auto flex flex-wrap items-center gap-1.5 pt-1">
          <For each={props.example.categories}>
            {(category) => (
              <Badge variant="outline" size="xs">
                {categoryLabel(category)}
              </Badge>
            )}
          </For>
          <span class="ml-auto text-xs text-ink-muted">
            {t('examples.materialsCount', {
              count: props.example.materials.length,
            })}
          </span>
        </div>
      </Card>
    </li>
  );
}
