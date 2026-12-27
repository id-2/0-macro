// The card, its states and how each request ends are ported from OpenBot's
// help-request card (CopilotKit/OpenBot, MIT; see ./LICENSE).
import { t } from '@app/lib/i18n';
import DoneIcon from '@icon/system/regular/check-circle.svg';
import GlobeIcon from '@icon/system/regular/globe.svg';
import WarningIcon from '@icon/system/regular/warning.svg';
import CloseIcon from '@icon/system/regular/x.svg';
import { Button } from '@ui';
import {
  createMemo,
  createSignal,
  createUniqueId,
  Match,
  Show,
  Switch,
} from 'solid-js';
import type { BrowserSource } from '../context/bot-profile-context';
import {
  type BrowserSession,
  followRequest,
  type HelpRequest,
  type HelpStatus,
  requestOpen,
} from './browser';
import { type BrowserControl, createBrowserControl } from './browser-control';
import {
  BrowserDialog,
  CancelRequestButton,
  ControlButton,
  ControlProblemLine,
  HolderBadge,
  RequestText,
} from './browser-dialog';
import { BrowserScreen } from './browser-screen';

/** The bot waits for its owner: what it needs, its screen and taking over. */
function HelpCard(props: {
  source: BrowserSource;
  control: BrowserControl;
  botName: string;
  /** The full-size view shows the screen, so the card doesn't. */
  covered: boolean;
  onOpen(): void;
}) {
  const titleId = createUniqueId();
  return (
    <section
      aria-labelledby={titleId}
      class="grid min-w-0 gap-3 rounded-xl border border-edge bg-surface px-4 py-3"
    >
      <div class="flex min-w-0 flex-wrap items-center justify-between gap-2">
        <h3
          id={titleId}
          class="min-w-0 text-sm font-medium break-words text-ink"
        >
          {t('botBrowser.needsYou', { name: props.botName })}
        </h3>
        <HolderBadge control={props.control} botName={props.botName} />
      </div>
      <RequestText control={props.control} />
      <Show when={!props.covered}>
        <BrowserScreen
          class="h-56 rounded-lg border border-edge-muted mobile:h-40"
          source={props.source}
          control={props.control}
          botName={props.botName}
          onTouch={props.onOpen}
        />
      </Show>
      <ControlProblemLine control={props.control} />
      <div class="flex flex-wrap items-center gap-2">
        <ControlButton control={props.control} onTaken={props.onOpen} />
        <Button size="sm" variant="secondary" onClick={() => props.onOpen()}>
          {t('botBrowser.open')}
        </Button>
        <CancelRequestButton control={props.control} />
      </div>
    </section>
  );
}

function endedTitle(status: HelpStatus): string {
  if (status === 'completed') return t('botBrowser.ended_completed');
  if (status === 'cancelled') return t('botBrowser.ended_cancelled');
  if (status === 'expired') return t('botBrowser.ended_expired');
  return t('botBrowser.ended_interrupted');
}

/** The request once it is over: one line with what came of it. */
function HelpEnded(props: { request: HelpRequest; onDismiss(): void }) {
  return (
    <section
      aria-label={t('botBrowser.requestEnded')}
      class="flex min-w-0 items-center gap-2 rounded-xl border border-edge bg-surface py-1.5 pr-1.5 pl-3 text-sm"
    >
      <Show
        when={props.request.status === 'completed'}
        fallback={<WarningIcon class="size-4 shrink-0 text-ink-muted" />}
      >
        <DoneIcon class="size-4 shrink-0 text-success" />
      </Show>
      <p role="status" class="min-w-0 flex-1 break-words text-ink">
        {endedTitle(props.request.status)}{' '}
        <span class="text-ink-muted">
          {t('botBrowser.asked', { reason: props.request.reason })}
        </span>
      </p>
      <Button
        size="icon-sm"
        variant="ghost"
        aria-label={t('botBrowser.dismiss')}
        onClick={() => props.onDismiss()}
      >
        <CloseIcon class="size-4" />
      </Button>
    </section>
  );
}

/** The bot has a browser open: which site, and the way to its screen. */
function LiveRow(props: {
  session: BrowserSession;
  control: BrowserControl;
  botName: string;
  onOpen(): void;
}) {
  const text = () => {
    if (props.session.state === 'taken') return t('botBrowser.rowHeld');
    if (props.session.state === 'waiting')
      return t('botBrowser.needsYou', { name: props.botName });
    return t('botBrowser.rowOpen', { name: props.botName });
  };
  return (
    <section
      aria-label={t('botBrowser.title', { name: props.botName })}
      class="grid min-w-0 gap-1 rounded-xl border border-edge bg-surface py-1.5 pr-1.5 pl-3"
    >
      <div class="flex min-w-0 flex-wrap items-center gap-2 text-sm">
        <GlobeIcon class="size-4 shrink-0 text-ink-muted" />
        <p class="min-w-0 flex-1 basis-40 break-words text-ink">
          {text()}
          <Show when={props.session.host}>
            {(host) => (
              <span class="ph-no-capture text-ink-muted"> · {host()}</span>
            )}
          </Show>
        </p>
        <Show when={props.control.held()}>
          <ControlButton control={props.control} />
        </Show>
        <Button size="sm" variant="secondary" onClick={() => props.onOpen()}>
          {t('botBrowser.open')}
        </Button>
      </div>
      <ControlProblemLine control={props.control} />
    </section>
  );
}

/**
 * A bot's browser where its owner meets the bot. While it is open: a row that
 * leads to its screen. In a chat (`withRequests`), a request for help is a card
 * until it is answered, then one line. Nothing where there is no browser.
 */
export function BrowserStatus(props: {
  source: BrowserSource;
  botName: string;
  withRequests?: boolean;
}) {
  const control = createBrowserControl(props.source);
  const [open, setOpen] = createSignal(false);
  const [dismissed, setDismissed] = createSignal<string>();

  const followed = createMemo((before: HelpRequest | undefined) =>
    followRequest(before, props.source.browser.data(), control.answered())
  );
  const request = () => (props.withRequests ? followed() : undefined);
  const asking = () => requestOpen(request());
  const ended = () => {
    const current = request();
    return current && !requestOpen(current) && current.id !== dismissed()
      ? current
      : undefined;
  };

  return (
    <>
      <Show when={ended()}>
        {(over) => (
          <HelpEnded
            request={over()}
            onDismiss={() => setDismissed(over().id)}
          />
        )}
      </Show>
      <Switch>
        <Match when={asking()}>
          <HelpCard
            source={props.source}
            control={control}
            botName={props.botName}
            covered={open()}
            onOpen={() => setOpen(true)}
          />
        </Match>
        <Match when={control.session()}>
          {(session) => (
            <LiveRow
              session={session()}
              control={control}
              botName={props.botName}
              onOpen={() => setOpen(true)}
            />
          )}
        </Match>
      </Switch>
      {/* Stays while the browser closes, so the person is told so. */}
      <BrowserDialog
        open={open()}
        onClose={() => setOpen(false)}
        source={props.source}
        control={control}
        botName={props.botName}
      />
    </>
  );
}
