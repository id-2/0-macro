// The words for a screen with nothing on it, and pressing the screen to be
// offered control, are ported from OpenBot (CopilotKit/OpenBot, MIT; see
// ./LICENSE).
import { t } from '@app/lib/i18n';
import { Button, cn, Spinner } from '@ui';
import { createMemo, type JSX, Match, Show, Switch } from 'solid-js';
import type { BrowserSource } from '../context/bot-profile-context';
import type { ScreenMode } from './browser';
import type { BrowserControl } from './browser-control';
import { createScreenLink } from './screen-link';

function Message(props: {
  role: 'status' | 'alert';
  busy?: boolean;
  title: string;
  hint?: string;
  children?: JSX.Element;
}) {
  return (
    <div
      role={props.role}
      class="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-surface p-4 text-center text-sm text-ink"
    >
      <Show when={props.busy}>
        <Spinner decorative />
      </Show>
      <p>{props.title}</p>
      <Show when={props.hint}>
        <p class="max-w-80 text-ink-muted">{props.hint}</p>
      </Show>
      {props.children}
    </div>
  );
}

function ScreenFrame(props: {
  source: BrowserSource;
  sessionId: string;
  mode: ScreenMode;
  round: number;
  tab: string | null | undefined;
  botName: string;
  onTouch(): void;
}) {
  // A read that couldn't tell the tab says nothing of a new one.
  const tab = createMemo((known: string | undefined) => props.tab ?? known);
  const link = createScreenLink({
    target: () => ({
      sessionId: props.sessionId,
      mode: props.mode,
      round: props.round,
      tab: tab(),
    }),
    open: (sessionId, mode) => props.source.openScreen(sessionId, mode),
    watching: (sessionId) => props.source.watching(sessionId),
  });

  return (
    <>
      <Show when={link.url()} keyed>
        {(url) => (
          <iframe
            title={t('botBrowser.screen', { name: props.botName })}
            src={url}
            // Its own origin is Cloudflare's, so it reaches nothing of Rox's.
            // It may not open windows or take this page elsewhere.
            sandbox="allow-scripts allow-same-origin allow-forms"
            referrerpolicy="no-referrer"
            tabIndex={props.mode === 'view' ? -1 : 0}
            class="absolute inset-0 size-full border-0"
            onLoad={() => link.loaded(url)}
          />
        )}
      </Show>
      <Show when={link.phase() === 'starting' || link.phase() === 'loading'}>
        <Message role="status" busy title={t('botBrowser.starting')} />
      </Show>
      <Show when={props.mode === 'view' && link.phase() === 'shown'}>
        {/* A shortcut for the pointer; the button beside the screen is the
            same for everybody else. */}
        <button
          type="button"
          aria-hidden="true"
          tabIndex={-1}
          class="absolute inset-0 size-full"
          onClick={() => props.onTouch()}
        />
      </Show>
      <Show when={link.phase() === 'failed'}>
        <Message role="alert" title={t('botBrowser.screenFailed')}>
          <Button size="sm" variant="secondary" onClick={() => link.renew()}>
            {t('common.retry')}
          </Button>
        </Message>
      </Show>
    </>
  );
}

/** The live screen of a bot's browser, or what stands in for it. */
export function BrowserScreen(props: {
  source: BrowserSource;
  control: BrowserControl;
  botName: string;
  /** Whether the owner's clicks and typing reach the page while they hold it. */
  interactive?: boolean;
  /** Loads the screen again each time it changes. */
  round?: number;
  /** The person pressed a screen they only watch. */
  onTouch(): void;
  class?: string;
}) {
  const mode = (): ScreenMode =>
    props.interactive && props.control.held() ? 'control' : 'view';

  return (
    // `ph-no-capture`: session replay would record the link and the page.
    <div
      class={cn(
        'ph-no-capture relative min-w-0 overflow-hidden bg-surface',
        props.class
      )}
    >
      <Switch
        fallback={
          <Message
            role="status"
            title={t('botBrowser.closed')}
            hint={t('botBrowser.closedHint')}
          />
        }
      >
        <Match when={!props.source.showsScreen}>
          <Message role="status" title={t('botBrowser.notHere')} />
        </Match>
        <Match when={props.control.session()}>
          {(session) => (
            // Before there is a page too: on a bank's site the bot opens none
            // until its owner has this screen in front of them.
            <>
              <ScreenFrame
                source={props.source}
                sessionId={session().id}
                mode={mode()}
                round={props.round ?? 0}
                tab={session().tab}
                botName={props.botName}
                onTouch={props.onTouch}
              />
              <Show when={!session().host && !props.control.held()}>
                <p
                  role="status"
                  class="pointer-events-none absolute inset-x-0 bottom-0 bg-surface p-2 text-center text-sm text-ink-muted"
                >
                  {t('botBrowser.noPage')}
                </p>
              </Show>
            </>
          )}
        </Match>
        <Match when={props.source.browser.status() === 'loading'}>
          <Message role="status" busy title={t('botBrowser.loading')} />
        </Match>
        <Match when={props.source.browser.status() === 'failed'}>
          <Message role="alert" title={t('botBrowser.loadFailed')}>
            <Button
              size="sm"
              variant="secondary"
              onClick={() => props.source.browser.retry()}
            >
              {t('common.retry')}
            </Button>
          </Message>
        </Match>
      </Switch>
    </div>
  );
}
