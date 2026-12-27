// The template gallery: pick an Open Design deck template, preview it in the
// same sandboxed frame the editor uses, and hand the chosen deck on once.

import { createResource, createSignal, For, Show } from 'solid-js';
import { buildDeckSrcdoc } from './deck-source';
import {
  DECK_TEMPLATES,
  type DeckTemplate,
  loadTemplateDeck,
} from './templates';

export type TemplatePick = {
  templateId: string;
  name: string;
  /** The template's deck HTML, unchanged. */
  html: string;
};

type Props = {
  t: (key: string, values?: Record<string, string | number>) => string;
  /** Called once, with the chosen template's deck. */
  onPick: (pick: TemplatePick) => void;
};

export function TemplateGallery(props: Props) {
  const [selected, setSelected] = createSignal<DeckTemplate>();
  const [picked, setPicked] = createSignal(false);
  const [deck] = createResource(
    () => selected()?.id,
    async (id) => (await loadTemplateDeck(id)) ?? null
  );

  const use = () => {
    const template = selected();
    const html = deck.state === 'ready' ? deck() : undefined;
    if (!template || !html || picked()) return;
    setPicked(true);
    props.onPick({ templateId: template.id, name: template.name, html });
  };

  return (
    <div class="flex size-full min-h-0" data-testid="open-design-gallery">
      <ul
        class="w-72 shrink-0 overflow-y-auto border-r border-edge"
        aria-label={props.t('gallery_title')}
      >
        <For each={DECK_TEMPLATES}>
          {(template) => (
            <li>
              <button
                type="button"
                class="flex w-full flex-col gap-1 px-3 py-2 text-left text-sm aria-pressed:bg-hover"
                aria-pressed={selected()?.id === template.id}
                onClick={() => setSelected(template)}
              >
                <span class="flex items-center gap-2">
                  <span class="truncate font-medium">{template.name}</span>
                  <span class="ml-auto flex shrink-0" aria-hidden="true">
                    <For each={template.colors}>
                      {(color) => (
                        <span
                          class="size-3 border border-edge"
                          style={{ background: color }}
                        />
                      )}
                    </For>
                  </span>
                </span>
                <span class="line-clamp-2 text-ink-muted">
                  {template.tagline}
                </span>
                <span class="text-xs text-ink-muted">
                  {props.t('gallery_slides', { count: template.slideCount })}
                  {' · '}
                  {props.t('gallery_attribution', {
                    name: template.author,
                    license: template.license,
                  })}
                </span>
              </button>
            </li>
          )}
        </For>
      </ul>
      <div class="flex min-w-0 flex-1 flex-col">
        <div class="flex items-center gap-2 border-b border-edge px-3 py-2 text-sm">
          <span class="truncate font-medium">
            {selected()?.name ?? props.t('gallery_title')}
          </span>
          <button
            type="button"
            class="ml-auto font-medium underline disabled:opacity-50"
            disabled={!selected() || deck.state !== 'ready' || picked()}
            onClick={use}
          >
            {props.t('gallery_use')}
          </button>
        </div>
        <Show
          when={deck.state === 'ready' && deck()}
          keyed
          fallback={
            <p class="p-4 text-ink-muted" role="status">
              {props.t(selected() ? 'status_loading' : 'gallery_choose')}
            </p>
          }
        >
          {(html) => (
            <iframe
              title={selected()?.name}
              class="min-h-0 flex-1 border-0 bg-white"
              sandbox="allow-scripts"
              srcdoc={buildDeckSrcdoc(html, false)}
            />
          )}
        </Show>
      </div>
    </div>
  );
}
