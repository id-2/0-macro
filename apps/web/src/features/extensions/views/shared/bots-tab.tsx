import { type TranslationKey, t } from '@app/lib/i18n';
import { Button, EmptyStatePanel } from '@ui';
import { createUniqueId, For, Match, Show, Switch } from 'solid-js';
import { errorText } from '../../components/labels';
import {
  BOT_CATEGORIES,
  type BotCategory,
  type BotTemplate,
} from '../../core/bots';
import { pickText } from '../../core/localized';
import { extensionsPath } from '../../core/route';
import type { ExtensionsScreen } from '../../primitives/screen';

const CATEGORY_KEYS = {
  mail: 'extensions.bots_category_mail',
  calendar: 'extensions.bots_category_calendar',
  tasks: 'extensions.bots_category_tasks',
  documents: 'extensions.bots_category_documents',
  sales: 'extensions.bots_category_sales',
  personal: 'extensions.bots_category_personal',
  other: 'extensions.bots_category_other',
} as const satisfies Record<BotCategory, TranslationKey>;

/** Round picture of a bot; its name stands beside it. */
export function BotAvatar(props: { src: string | undefined; class: string }) {
  return (
    <Show when={props.src}>
      {(src) => (
        <img
          src={src()}
          alt=""
          class={`shrink-0 rounded-full object-cover ${props.class}`}
        />
      )}
    </Show>
  );
}

function TemplateTile(props: {
  template: BotTemplate;
  language: string;
  owned: boolean;
  /** Opens the template's screen, which adds the bot or leads to its chat. */
  onOpen: () => void;
}) {
  const name = () => pickText(props.template.name, props.language);
  return (
    <article
      class="flex min-w-0 flex-col gap-2 rounded-lg border border-edge-muted p-3"
      data-testid="bot-template"
      data-package={props.template.id}
    >
      <div class="flex min-w-0 items-center gap-3">
        <BotAvatar src={props.template.avatar} class="size-10" />
        <h3 class="min-w-0 flex-1 text-sm font-semibold text-ink">
          <a
            href={extensionsPath('bots', props.template.id)}
            class="rounded-sm focus-visible:outline-2 focus-visible:outline-accent"
            onClick={(event) => {
              if (event.metaKey || event.ctrlKey) return;
              event.preventDefault();
              props.onOpen();
            }}
          >
            {name()}
          </a>
        </h3>
      </div>
      <p class="text-sm text-ink-muted">
        {pickText(props.template.description, props.language)}
      </p>
      <div class="mt-auto flex items-center justify-end gap-2">
        <Show when={props.owned}>
          <span class="min-w-0 flex-1 truncate text-xs text-ink-muted">
            {t('extensions.bots_added')}
          </span>
        </Show>
        <Button
          type="button"
          size="sm"
          variant={props.owned ? 'secondary' : 'primary'}
          aria-label={
            props.owned
              ? t('extensions.bots_viewNamed', { name: name() })
              : t('extensions.bots_addNamed', { name: name() })
          }
          onClick={() => props.onOpen()}
        >
          {props.owned ? t('extensions.bots_view') : t('extensions.bots_add')}
        </Button>
      </div>
    </article>
  );
}

/** The person's bots made from the catalog: updates and withdrawn templates. */
function FromCatalog(props: { screen: ExtensionsScreen }) {
  const headingId = createUniqueId();
  const bots = () => props.screen.bots.installed();
  return (
    <Show when={bots().length > 0}>
      <section aria-labelledby={headingId} class="flex flex-col gap-2">
        <h2 id={headingId} class="text-sm font-semibold text-ink">
          {t('extensions.bots_yours')}
        </h2>
        <ul class="flex flex-col divide-y divide-edge-muted rounded-lg border border-edge-muted">
          <For each={bots()}>
            {(bot) => (
              <li
                class="flex min-w-0 flex-wrap items-center gap-3 px-3 py-2"
                data-testid="catalog-bot"
              >
                <BotAvatar src={bot.avatarUrl} class="size-8" />
                <div class="min-w-0 flex-1">
                  <p class="flex flex-wrap items-baseline gap-x-2 text-sm text-ink">
                    <span class="font-medium">{bot.name}</span>
                    <Show when={bot.handle}>
                      {(handle) => (
                        <span class="text-ink-muted">
                          {t('extensions.bots_tag', { handle: handle() })}
                        </span>
                      )}
                    </Show>
                  </p>
                  <Show when={bot.withdrawn}>
                    <p class="text-xs text-ink-muted">
                      {t('extensions.bots_withdrawn')}.{' '}
                      {t('extensions.bots_withdrawnHint')}
                    </p>
                  </Show>
                </div>
                <Show when={bot.update}>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    onClick={() => props.screen.setTab('updates')}
                  >
                    {t('extensions.bots_seeUpdate')}
                  </Button>
                </Show>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  aria-label={t('extensions.bots_openProfileNamed', {
                    name: bot.name,
                  })}
                  onClick={() => props.screen.openBot(bot.botId)}
                >
                  {t('extensions.bots_openProfile')}
                </Button>
              </li>
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}

function CategoryChips(props: {
  selected: BotCategory | undefined;
  onSelect: (category: BotCategory | undefined) => void;
}) {
  const chip = (category: BotCategory | undefined, label: string) => (
    <Button
      type="button"
      size="sm"
      variant={props.selected === category ? 'primary' : 'secondary'}
      aria-pressed={props.selected === category}
      onClick={() => props.onSelect(category)}
    >
      {label}
    </Button>
  );
  return (
    <div
      role="group"
      aria-label={t('extensions.bots_categories')}
      class="flex flex-wrap items-center gap-2"
    >
      {chip(undefined, t('extensions.bots_categoryAll'))}
      <For each={BOT_CATEGORIES.filter((category) => category !== 'other')}>
        {(category) => <>{chip(category, t(CATEGORY_KEYS[category]))}</>}
      </For>
    </div>
  );
}

/** Ready-made bots on shelves by category. Adding one opens its own screen. */
export function BotsTab(props: {
  screen: ExtensionsScreen;
  columns: 'grid' | 'list';
}) {
  const store = () => props.screen.bots;
  const view = () => store().list();
  const count = () => {
    const current = view();
    return current.t === 'ready'
      ? current.shelves.reduce((sum, shelf) => sum + shelf.templates.length, 0)
      : 0;
  };
  const owned = (id: string) =>
    store()
      .installed()
      .some((bot) => bot.templateId === id);
  return (
    <div class="flex flex-col gap-5">
      <div class="flex flex-col gap-1">
        <h2 class="text-base font-semibold text-ink">
          {t('extensions.bots_title')}
        </h2>
        <p class="max-w-prose text-sm text-ink-muted">
          {t('extensions.bots_intro')}
        </p>
      </div>
      <FromCatalog screen={props.screen} />
      <CategoryChips
        selected={store().category()}
        onSelect={(category) => store().setCategory(category)}
      />
      <p aria-live="polite" class="sr-only">
        {view().t === 'ready'
          ? t('extensions.bots_count', { count: count() })
          : ''}
      </p>
      <Switch>
        <Match when={view().t === 'loading'}>
          <p role="status" class="text-sm text-ink-muted">
            {t('extensions.bots_loading')}
          </p>
        </Match>
        <Match
          when={(() => {
            const current = view();
            return current.t === 'error' ? current : undefined;
          })()}
        >
          {(failed) => (
            <div role="alert" class="flex flex-wrap items-center gap-3 text-sm">
              <span>
                {t('extensions.bots_loadFailed')}{' '}
                {errorText(failed().failure.code)}
              </span>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                onClick={() => store().retry()}
              >
                {t('extensions.retry')}
              </Button>
            </div>
          )}
        </Match>
        <Match when={view().t === 'empty'}>
          <EmptyStatePanel title={t('extensions.bots_empty')} />
        </Match>
        <Match
          when={(() => {
            const current = view();
            return current.t === 'no-match' ? current : undefined;
          })()}
        >
          {(none) => (
            <EmptyStatePanel
              title={t('extensions.bots_noMatch', { query: none().query })}
            />
          )}
        </Match>
        <Match
          when={(() => {
            const current = view();
            return current.t === 'ready' ? current : undefined;
          })()}
        >
          {(ready) => (
            <For each={ready().shelves}>
              {(shelf) => (
                <section
                  aria-label={t(CATEGORY_KEYS[shelf.category])}
                  class="flex flex-col gap-2"
                >
                  <h2 class="text-sm font-semibold text-ink">
                    {t(CATEGORY_KEYS[shelf.category])}
                  </h2>
                  <div
                    class={
                      props.columns === 'grid'
                        ? 'grid grid-cols-1 gap-3 @[640px]/extensions:grid-cols-2 @[1100px]/extensions:grid-cols-4'
                        : 'flex flex-col gap-2'
                    }
                  >
                    <For each={shelf.templates}>
                      {(template) => (
                        <TemplateTile
                          template={template}
                          language={props.screen.language()}
                          owned={owned(template.id)}
                          onOpen={() => props.screen.openPackage(template.id)}
                        />
                      )}
                    </For>
                  </div>
                </section>
              )}
            </For>
          )}
        </Match>
      </Switch>
    </div>
  );
}
