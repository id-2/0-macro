import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  Show,
} from 'solid-js';
import {
  HISTORY_LIMIT,
  type Observation,
  observeReplies,
  type Sample,
  summarize,
  type Vote,
} from './core/feedback';
import { createFeedbackStore, type FeedbackStore } from './feedback-store';

// Observe the fold before transcript filtering or virtualization. A response
// can already be present when an acceptance callback reaches the store.
export function createReplyFeedback(
  owner: Accessor<string | undefined>,
  sessionId: Accessor<string | undefined>,
  messages: Accessor<readonly Observation[]>
) {
  const store = createFeedbackStore(owner);
  const replies = createMemo(() => {
    const id = sessionId();
    const user = store.owner();
    const data = store.data();
    if (
      !id ||
      !user ||
      data.paused ||
      !data.rows.some((row) => row.sessionId === id)
    )
      return;
    return observeReplies(data.rows, user, id, messages());
  });
  createEffect(() => {
    const result = replies();
    if (result && result.rows !== store.data().rows) store.settle(result.rows);
  });
  return {
    store,
    forMessage: (message: Observation) => {
      if (
        message.author.kind === 'agent' &&
        message.agentSessionId === sessionId() &&
        !message.pending &&
        message.stop?.kind === 'end_turn'
      )
        return replies()?.ratings.get(message.turn);
    },
  };
}

export function RequestRating(props: { sample: Sample; store: FeedbackStore }) {
  const toggle = (vote: Vote) =>
    props.store.vote(
      props.sample.attempt,
      props.sample.vote === vote ? undefined : vote
    );
  return (
    <div
      data-composer-controls
      class="mt-2 flex min-w-0 flex-wrap items-center gap-1 text-xs text-ink-muted"
      role="group"
      aria-label={t('agentControls.feedbackQuestion')}
    >
      <span class="mr-1">{t('agentControls.feedbackQuestion')}</span>
      <Button
        type="button"
        size="sm"
        class="min-h-9 min-w-9"
        variant={props.sample.vote === 'helpful' ? 'secondary' : 'ghost'}
        aria-pressed={props.sample.vote === 'helpful'}
        onClick={() => toggle('helpful')}
      >
        {t('agentControls.feedbackYes')}
      </Button>
      <Button
        type="button"
        size="sm"
        class="min-h-9 min-w-9"
        variant={props.sample.vote === 'unhelpful' ? 'secondary' : 'ghost'}
        aria-pressed={props.sample.vote === 'unhelpful'}
        onClick={() => toggle('unhelpful')}
      >
        {t('agentControls.feedbackNo')}
      </Button>
      <span role="status">
        <Show when={props.sample.vote}>
          {t('agentControls.feedbackSaved')}
        </Show>
      </span>
    </div>
  );
}

export function FeedbackSummary(props: { store: FeedbackStore }) {
  const stats = createMemo(() => summarize(props.store.data().rows));
  const [confirm, setConfirm] = createSignal(false);
  const paused = () => props.store.data().paused;
  const coverage = () => {
    const { helpful, rated } = stats();
    return rated
      ? t('agentControls.feedbackRatio', {
          helpful,
          rated,
          percent: Math.round((helpful * 100) / rated),
        })
      : t('agentControls.feedbackUnrated');
  };
  return (
    <details
      class="min-w-0 shrink-0 rounded-xl border border-edge-muted px-3 text-xs text-ink-muted"
      onToggle={(e) => {
        if (!e.currentTarget.open) setConfirm(false);
      }}
    >
      <summary class="cursor-pointer py-2.5 text-sm text-ink focus-visible:outline-accent">
        {t('agentControls.feedbackTitle')}
        <span class="ml-1 text-xs text-ink-muted">
          {paused() ? t('agentControls.feedbackPaused') : coverage()}
        </span>
      </summary>
      <div class="flex min-w-0 flex-col gap-2 pb-3">
        <p>{t('agentControls.feedbackExplain')}</p>
        <Show when={props.store.temporary()}>
          <p role="status">{t('agentControls.feedbackVolatile')}</p>
        </Show>
        <Show
          when={stats().attempts}
          fallback={<p>{t('agentControls.feedbackEmpty')}</p>}
        >
          <dl class="grid grid-cols-[1fr_auto] gap-x-2 gap-y-1 rounded-lg bg-panel p-2.5 text-ink [&_dd]:text-right [&_dd]:tabular-nums">
            <dt>{t('agentControls.feedbackTotal')}</dt>
            <dd>{stats().attempts}</dd>
            <dt>{t('agentControls.feedbackSent')}</dt>
            <dd>{stats().accepted}</dd>
            <dt>{t('agentControls.feedbackEnded')}</dt>
            <dd>{stats().completed}</dd>
            <dt>{t('agentControls.feedbackRated')}</dt>
            <dd>{stats().rated}</dd>
            <dt>{t('agentControls.feedbackHelpful')}</dt>
            <dd>{stats().helpful}</dd>
            <Show when={stats().queued}>
              <dt>{t('agentControls.feedbackQueued')}</dt>
              <dd>{stats().queued}</dd>
            </Show>
            <Show when={stats().pending}>
              <dt>{t('agentControls.feedbackWaiting')}</dt>
              <dd>{stats().pending}</dd>
            </Show>
            <Show when={stats().rejected}>
              <dt>{t('agentControls.feedbackFailed')}</dt>
              <dd>{stats().rejected}</dd>
            </Show>
            <Show when={stats().interrupted}>
              <dt>{t('agentControls.feedbackStopped')}</dt>
              <dd>{stats().interrupted}</dd>
            </Show>
            <Show when={stats().discarded}>
              <dt>{t('agentControls.feedbackDropped')}</dt>
              <dd>{stats().discarded}</dd>
            </Show>
            <Show when={stats().timed}>
              <dt>{t('agentControls.feedbackTime', { n: stats().timed })}</dt>
              <dd>
                {t('agentControls.feedbackMs', { ms: stats().meanMs ?? 0 })}
              </dd>
            </Show>
            <Show when={stats().json}>
              <dt>{t('agentControls.feedbackJson')}</dt>
              <dd>
                {stats().valid} / {stats().json}
              </dd>
            </Show>
          </dl>
        </Show>
        <p>{t('agentControls.feedbackPrivacy', { limit: HISTORY_LIMIT })}</p>
        <div class="flex flex-wrap items-center gap-1">
          <Button
            type="button"
            size="sm"
            class="min-h-9"
            variant="secondary"
            onClick={() => props.store.pause(!paused())}
          >
            {paused()
              ? t('agentControls.feedbackResume')
              : t('agentControls.feedbackPause')}
          </Button>
          <Show when={!!stats().attempts && !confirm()}>
            <Button
              type="button"
              size="sm"
              class="min-h-9"
              variant="ghost"
              onClick={() => setConfirm(true)}
            >
              {t('agentControls.feedbackReset')}
            </Button>
          </Show>
        </div>
        <Show when={confirm()}>
          <div class="flex flex-wrap items-center gap-1">
            <p class="basis-full text-ink">
              {t('agentControls.feedbackConfirm')}
            </p>
            <Button
              type="button"
              size="sm"
              class="min-h-9"
              variant="secondary"
              onClick={() => setConfirm(false)}
            >
              {t('agentControls.feedbackCancel')}
            </Button>
            <Button
              type="button"
              size="sm"
              class="min-h-9"
              variant="ghost"
              onClick={() => {
                props.store.reset();
                setConfirm(false);
              }}
            >
              {t('agentControls.feedbackDelete')}
            </Button>
          </div>
        </Show>
      </div>
    </details>
  );
}
