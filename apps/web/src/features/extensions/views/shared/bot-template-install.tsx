import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import { Button, EmptyStatePanel, Spinner } from '@ui';
import { createUniqueId, For, type JSX, Match, Show, Switch } from 'solid-js';
import { errorText } from '../../components/labels';
import { appName, type BotTemplate, type InstalledBot } from '../../core/bots';
import { pickText } from '../../core/localized';
import type { BotPreview } from '../../core/types';
import type { BotInstallView, BotStore } from '../../primitives/bots';
import type { ExtensionsScreen } from '../../primitives/screen';
import { BotAvatar } from './bots-tab';

/** The view when it is of kind `t`, else undefined; narrows for `Match`. */
function viewOf<T extends BotInstallView['t']>(
  view: BotInstallView,
  kind: T
): Extract<BotInstallView, { t: T }> | undefined {
  return view.t === kind
    ? (view as Extract<BotInstallView, { t: T }>)
    : undefined;
}

function Busy(props: { children: JSX.Element }) {
  return (
    <p role="status" class="flex items-center gap-2 text-sm text-ink-muted">
      <Spinner size="sm" decorative />
      {props.children}
    </p>
  );
}

function Section(props: { title: string; children: JSX.Element }) {
  const headingId = createUniqueId();
  return (
    <section aria-labelledby={headingId} class="flex flex-col gap-2">
      <h2 id={headingId} class="text-sm font-semibold text-ink">
        {props.title}
      </h2>
      {props.children}
    </section>
  );
}

function Connections(props: { bot: BotPreview; store: BotStore }) {
  const missing = () => props.bot.connections.some((app) => !app.connected);
  return (
    <Section title={t('extensions.bots_connections')}>
      <Show
        when={props.bot.connections.length > 0}
        fallback={
          <p class="text-sm text-ink-muted">
            {t('extensions.bots_connectionsNone')}
          </p>
        }
      >
        <ul class="flex flex-col divide-y divide-edge-muted rounded-lg border border-edge-muted">
          <For each={props.bot.connections}>
            {(connection) => {
              const name = () => appName(connection.app);
              return (
                <li
                  class="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1 px-3 py-2 text-sm"
                  data-app={connection.app}
                >
                  <span class="min-w-0 flex-1 text-ink">{name()}</span>
                  <Show
                    when={!connection.connected}
                    fallback={
                      <span class="text-ink-muted">
                        {t('extensions.bots_connected')}
                      </span>
                    }
                  >
                    <span class="text-ink-muted">
                      {t('extensions.bots_notConnected')}
                    </span>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      disabled={props.store.connecting() !== undefined}
                      aria-label={t('extensions.bots_connectNamed', {
                        name: name(),
                      })}
                      onClick={() =>
                        fireAndForget(
                          props.store.connect(connection.app),
                          'extensions'
                        )
                      }
                    >
                      {props.store.connecting() === connection.app
                        ? t('extensions.bots_connecting')
                        : t('extensions.bots_connect')}
                    </Button>
                  </Show>
                  <Show when={props.store.connectFailed() === connection.app}>
                    <p role="alert" class="basis-full text-failure">
                      {t('extensions.bots_connectFailed', { name: name() })}
                    </p>
                  </Show>
                </li>
              );
            }}
          </For>
        </ul>
        <Show when={missing()}>
          <p class="text-sm text-ink-muted">
            {t('extensions.bots_connectLater')}
          </p>
        </Show>
      </Show>
    </Section>
  );
}

function Automations(props: { bot: BotPreview; store: BotStore }) {
  return (
    <Section title={t('extensions.bots_automations')}>
      <Show
        when={props.bot.automations.length > 0}
        fallback={
          <p class="text-sm text-ink-muted">
            {t('extensions.bots_automationsNone')}
          </p>
        }
      >
        <ul class="flex flex-col gap-1 text-sm text-ink">
          <For each={props.bot.automations}>
            {(automation) => (
              <li data-testid="bot-automation">
                {automation.name}
                <Show when={props.store.isHeldBack(automation.id)}>
                  <span class="block text-ink-muted">
                    {t('extensions.bots_automationHeldBack')}
                  </span>
                </Show>
                <Show when={automation.missingConnections.length > 0}>
                  <span class="block text-ink-muted">
                    {t('extensions.bots_automationNeeds', {
                      apps: automation.missingConnections
                        .map(appName)
                        .join(', '),
                    })}
                  </span>
                </Show>
              </li>
            )}
          </For>
        </ul>
        <p class="text-sm text-ink-muted">
          {t('extensions.bots_automationsOff')}
        </p>
      </Show>
    </Section>
  );
}

/** No free slot: what to do, with a way to each bot that takes one. */
function LimitReached(props: { screen: ExtensionsScreen }) {
  const store = () => props.screen.bots;
  return (
    <div class="flex flex-col gap-3" data-testid="bot-limit">
      <div role="alert" class="flex flex-col gap-1 text-sm">
        <p class="font-semibold text-ink">{t('extensions.bots_limitTitle')}</p>
        <Show when={store().own().length > 0}>
          <p class="text-ink-muted">
            {t('extensions.bots_limitBody', { count: store().own().length })}
          </p>
        </Show>
      </div>
      <ul class="flex flex-col divide-y divide-edge-muted rounded-lg border border-edge-muted">
        <For each={store().own()}>
          {(bot) => (
            <li class="flex min-w-0 items-center gap-3 px-3 py-2 text-sm">
              <BotAvatar src={bot.avatarUrl} class="size-6" />
              <span class="min-w-0 flex-1 truncate text-ink">{bot.name}</span>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                aria-label={t('extensions.bots_openProfileNamed', {
                  name: bot.name,
                })}
                onClick={() => props.screen.openBot(bot.id, 'settings')}
              >
                {t('extensions.bots_openProfile')}
              </Button>
            </li>
          )}
        </For>
      </ul>
      <div>
        <Button
          type="button"
          variant="secondary"
          onClick={() => store().plan()}
        >
          {t('extensions.bots_limitCheck')}
        </Button>
      </div>
    </div>
  );
}

function Header(props: { template: BotTemplate; language: string }) {
  return (
    <div class="flex min-w-0 items-center gap-4">
      <BotAvatar src={props.template.avatar} class="size-16" />
      <div class="flex min-w-0 flex-col gap-1">
        <h1
          ref={(el) => {
            queueMicrotask(() => el.focus());
          }}
          tabIndex={-1}
          class="text-lg font-semibold text-ink outline-none"
        >
          {pickText(props.template.name, props.language)}
        </h1>
        <p class="text-sm text-ink-muted">
          {pickText(props.template.description, props.language)}
        </p>
      </div>
    </div>
  );
}

/** The person has this bot: a way to its chat instead of another copy. */
function Owned(props: { bots: InstalledBot[]; screen: ExtensionsScreen }) {
  return (
    <Section title={t('extensions.bots_owned')}>
      <ul class="flex flex-col divide-y divide-edge-muted rounded-lg border border-edge-muted">
        <For each={props.bots}>
          {(bot) => (
            <li class="flex min-w-0 items-center gap-3 px-3 py-2 text-sm">
              <BotAvatar src={bot.avatarUrl} class="size-6" />
              <span class="min-w-0 flex-1 truncate text-ink">
                {bot.name}
                <Show when={bot.handle}>
                  {(handle) => (
                    <span class="text-ink-muted">
                      {' '}
                      {t('extensions.bots_tag', { handle: handle() })}
                    </span>
                  )}
                </Show>
              </span>
              <Button
                type="button"
                size="sm"
                variant="primary"
                aria-label={t('extensions.bots_openChatNamed', {
                  name: bot.name,
                })}
                onClick={() => props.screen.openBotChat(bot.botId)}
              >
                {t('extensions.bots_openChat')}
              </Button>
            </li>
          )}
        </For>
      </ul>
    </Section>
  );
}

function Review(props: { bot: BotPreview; store: BotStore }) {
  return (
    <>
      <Connections bot={props.bot} store={props.store} />
      <Automations bot={props.bot} store={props.store} />
      <div>
        <Button
          type="button"
          variant="primary"
          disabled={props.store.connecting() !== undefined}
          onClick={() => fireAndForget(props.store.confirm(), 'extensions')}
        >
          {t('extensions.bots_confirm')}
        </Button>
      </div>
    </>
  );
}

/**
 * One ready-made bot before it becomes the person's own: what it connects to,
 * what it can do by itself, and the one button that adds it.
 */
export function BotTemplateInstall(props: {
  screen: ExtensionsScreen;
  /** The mobile shell has its own Back. */
  backInShell?: boolean;
}) {
  const store = () => props.screen.bots;
  const view = () => store().install();
  const template = () => {
    const current = view();
    return 'template' in current ? current.template : undefined;
  };
  return (
    <article class="mx-auto flex w-full max-w-2xl flex-col gap-5">
      <Show when={!props.backInShell}>
        <div>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => props.screen.back()}
          >
            <ArrowLeftIcon class="size-4" aria-hidden="true" />
            {t('extensions.back')}
          </Button>
        </div>
      </Show>
      {/* Keyed by id: a refetched catalog must not take the focus again. */}
      <Show when={template()?.id} keyed>
        <Show when={template()}>
          {(open) => (
            <Header template={open()} language={props.screen.language()} />
          )}
        </Show>
      </Show>
      <Switch>
        <Match when={view().t === 'loading'}>
          <Busy>{t('extensions.bots_loading')}</Busy>
        </Match>
        <Match when={viewOf(view(), 'error')}>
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
        <Match when={view().t === 'withdrawn'}>
          <EmptyStatePanel
            title={t('extensions.bots_notFoundTitle')}
            description={t('extensions.bots_notFoundBody')}
          />
        </Match>
        <Match when={viewOf(view(), 'owned')}>
          {(owned) => <Owned bots={owned().bots} screen={props.screen} />}
        </Match>
        <Match when={view().t === 'planning'}>
          <Busy>{t('extensions.bots_planning')}</Busy>
        </Match>
        <Match when={view().t === 'limit'}>
          <LimitReached screen={props.screen} />
        </Match>
        <Match when={viewOf(view(), 'review')}>
          {(review) => <Review bot={review().bot} store={store()} />}
        </Match>
        <Match when={view().t === 'installing'}>
          <Busy>{t('extensions.bots_installing')}</Busy>
        </Match>
        <Match when={view().t === 'opening'}>
          <Busy>{t('extensions.bots_opening')}</Busy>
        </Match>
        <Match when={viewOf(view(), 'failed')}>
          {(failed) => (
            <div class="flex flex-col items-start gap-3 text-sm">
              <p role="alert" class="text-failure">
                {t('extensions.bots_failed', {
                  reason: errorText(failed().code),
                })}
              </p>
              <Button
                type="button"
                variant="primary"
                onClick={() => store().plan()}
              >
                {t('extensions.retry')}
              </Button>
            </div>
          )}
        </Match>
        <Match when={view().t === 'unknown'}>
          <div class="flex flex-col items-start gap-3 text-sm">
            <p role="alert">{t('extensions.bots_unknown')}</p>
            <Button
              type="button"
              variant="primary"
              onClick={() => fireAndForget(store().checkStatus(), 'extensions')}
            >
              {t('extensions.bots_check')}
            </Button>
          </div>
        </Match>
      </Switch>
    </article>
  );
}
