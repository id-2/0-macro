import { compactAge } from '@app/features/agents-view/core/format-age';
import { formatLocale, t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { Button, Skeleton, TextField } from '@ui';
import {
  type Accessor,
  createUniqueId,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { match } from 'ts-pattern';
import type { AnswerPhase } from '../../core/session-answer';
import { canAnswer, type SessionOutcome } from '../../core/session-outcome';
import {
  HomeListError,
  type HomeWidgetAction,
  HomeWidgetFrame,
  HomeWidgetNotice,
} from '../HomeWidgetFrame';
import type { HomeListStatus } from '../types';

export type ReviewedSession = {
  id: string;
  name: string;
  waiting: boolean;
  time?: number;
};

/** What is known about a session's latest turn. */
export type SessionReviewState =
  | { status: 'loading' | 'error' | 'no_access' }
  | { status: 'ready'; outcome: SessionOutcome; canEdit: boolean };

/** Why this session is listed, which its history may correct. */
function stateLabel(session: ReviewedSession, review: SessionReviewState) {
  if (review.status !== 'ready')
    return session.waiting
      ? t('homeWidgets.sessionWaiting')
      : t('homeWidgets.sessionFinished');
  return match(review.outcome.kind)
    .with('asks', () => t('homeWidgets.sessionWaiting'))
    .with('finished', 'none', () => t('homeWidgets.sessionFinished'))
    .with('failed', () => t('homeWidgets.sessionFailed'))
    .with('stopped', () => t('homeWidgets.sessionStopped'))
    .with('working', () => t('homeWidgets.sessionWorking'))
    .exhaustive();
}

/** The person's answer to one session, kept while its result refreshes. */
export type SessionAnswering = {
  phase: AnswerPhase;
  /** The comment being written; `undefined` while there is none. */
  comment: string | undefined;
  onComment: (comment: string | undefined) => void;
  onApprove: () => void;
  onSendComment: () => void;
};

function CommentForm(props: { comment: string; answering: SessionAnswering }) {
  const sending = () => props.answering.phase === 'sending';
  const cancel = () => props.answering.onComment(undefined);
  const send = () => {
    if (props.comment.trim() && !sending()) props.answering.onSendComment();
  };
  return (
    <form
      class="flex flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      <TextField value={props.comment} onChange={props.answering.onComment}>
        <TextField.Label>{t('homeWidgets.commentLabel')}</TextField.Label>
        <TextField.TextArea
          autoResize
          ref={(element: HTMLTextAreaElement) =>
            queueMicrotask(() => element.focus())
          }
          placeholder={t('homeWidgets.commentPlaceholder')}
          onKeyDown={(event: KeyboardEvent) => {
            if (event.key === 'Escape') cancel();
            if (event.key !== 'Enter' || !(event.metaKey || event.ctrlKey))
              return;
            event.preventDefault();
            send();
          }}
        />
      </TextField>
      <div class="flex flex-wrap gap-2">
        <Button
          type="submit"
          variant="primary"
          size="sm"
          disabled={sending() || !props.comment.trim()}
        >
          {t('homeWidgets.commentSend')}
        </Button>
        <Button variant="ghost" size="sm" onClick={cancel}>
          {t('homeWidgets.commentCancel')}
        </Button>
      </div>
    </form>
  );
}

function AnswerStatus(props: { phase: AnswerPhase }) {
  const text = () =>
    match(props.phase)
      .with('idle', () => undefined)
      .with('sending', () => t('homeWidgets.answerSending'))
      .with('sent', () => t('homeWidgets.answerSent'))
      .with('failed', () => t('homeWidgets.answerFailed'))
      .with('moved_on', () => t('homeWidgets.answerMovedOn'))
      .exhaustive();
  return (
    <p role="status" class="text-xs text-ink-muted empty:hidden">
      {text()}
    </p>
  );
}

/** The next steps and the two answers to them. */
function SessionAnswer(props: {
  name: string;
  outcome: SessionOutcome;
  answering: SessionAnswering;
}) {
  const stepsId = createUniqueId();
  const hasSteps = () => props.outcome.nextSteps.length > 0;
  const sending = () => props.answering.phase === 'sending';
  return (
    <div class="flex flex-col gap-2">
      <Show when={hasSteps()}>
        <div>
          <h4 id={stepsId} class="text-xs font-medium text-ink-muted">
            {t('homeWidgets.nextSteps')}
          </h4>
          <ol
            aria-labelledby={stepsId}
            class="mt-0.5 list-decimal pl-5 text-sm text-ink"
          >
            <For each={props.outcome.nextSteps}>
              {(step) => <li class="wrap-break-word">{step}</li>}
            </For>
          </ol>
          <Show when={props.outcome.tooManySteps}>
            <p class="mt-1 text-xs text-ink-muted">
              {t('homeWidgets.tooManySteps')}
            </p>
          </Show>
        </div>
      </Show>
      <Show when={props.answering.phase !== 'sent'}>
        <Show
          when={props.answering.comment !== undefined}
          fallback={
            <div class="flex flex-wrap gap-2">
              {/* OK agrees to exactly the steps on screen, so never to a cut list. */}
              <Show when={hasSteps() && !props.outcome.tooManySteps}>
                <Button
                  variant="primary"
                  size="sm"
                  disabled={sending()}
                  aria-label={t('homeWidgets.approveNamed', {
                    name: props.name,
                  })}
                  onClick={() => props.answering.onApprove()}
                >
                  {t('homeWidgets.approve')}
                </Button>
              </Show>
              <Button
                variant="secondary"
                size="sm"
                disabled={sending()}
                aria-label={t(
                  hasSteps()
                    ? 'homeWidgets.changeNamed'
                    : 'homeWidgets.commentNamed',
                  { name: props.name }
                )}
                onClick={() => props.answering.onComment('')}
              >
                {hasSteps()
                  ? t('homeWidgets.change')
                  : t('homeWidgets.comment')}
              </Button>
            </div>
          }
        >
          <CommentForm
            comment={props.answering.comment ?? ''}
            answering={props.answering}
          />
        </Show>
      </Show>
    </div>
  );
}

/** One session: how its latest turn ended and what the person can do about it. */
export function SessionReviewCard(props: {
  session: ReviewedSession;
  review: SessionReviewState;
  /** Whether to show the next steps and the answers. */
  nextSteps: boolean;
  answering: SessionAnswering;
  onOpen: () => void;
  onRetry: () => void;
}) {
  const name = () => props.session.name || t('home.untitled');
  const ready = () =>
    props.review.status === 'ready' ? props.review : undefined;
  const openSession = () => (
    <Button variant="secondary" size="sm" onClick={() => props.onOpen()}>
      {t('homeWidgets.openSession')}
    </Button>
  );
  return (
    <li class="flex flex-col gap-1.5 px-2 py-2">
      <div class="flex items-center gap-2">
        <h3 class="min-w-0 flex-1">
          <button
            type="button"
            onClick={() => props.onOpen()}
            class="block max-w-full truncate rounded-md text-left text-sm font-medium text-ink outline-none hover:underline focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-edge-focus touch:min-h-9"
          >
            {name()}
          </button>
        </h3>
        <span class="shrink-0 rounded-md bg-hover px-1.5 py-0.5 text-xs text-ink-muted">
          {stateLabel(props.session, props.review)}
        </span>
        <Show when={props.session.time}>
          {(time) => (
            <span class="shrink-0 text-xs tabular-nums text-ink-muted">
              {compactAge(time(), Date.now(), formatLocale())}
            </span>
          )}
        </Show>
      </div>
      <Switch>
        <Match when={props.review.status === 'loading'}>
          <Skeleton.Root
            label={t('home.loading')}
            class="flex flex-col gap-2 py-1"
          >
            <Skeleton.Box class="h-4 w-4/5" />
            <Skeleton.Box class="h-4 w-1/2" />
          </Skeleton.Root>
        </Match>
        <Match when={props.review.status === 'no_access'}>
          <p class="text-sm text-ink-muted">
            {t('homeWidgets.sessionNoAccess')}
          </p>
        </Match>
        <Match when={props.review.status === 'error'}>
          <div role="alert" class="flex flex-wrap items-center gap-2">
            <span class="text-sm text-ink">
              {t('homeWidgets.sessionLoadFailed')}
            </span>
            <Button
              variant="secondary"
              size="xs"
              onClick={() => props.onRetry()}
            >
              {t('home.retry')}
            </Button>
          </div>
        </Match>
        <Match when={ready()}>
          {(review) => (
            <>
              <Show when={review().outcome.kind !== 'working'}>
                <p class="line-clamp-4 text-sm text-ink wrap-break-word">
                  {review().outcome.summary || t('homeWidgets.noSummary')}
                </p>
              </Show>
              <Show when={props.nextSteps}>
                <Switch>
                  <Match when={review().outcome.kind === 'asks'}>
                    <p class="text-sm text-ink-muted">
                      {t('homeWidgets.asksInSession')}
                    </p>
                    <div>{openSession()}</div>
                  </Match>
                  <Match
                    when={canAnswer(review().outcome) && !review().canEdit}
                  >
                    <p class="text-xs text-ink-muted">
                      {t('homeWidgets.readOnly')}
                    </p>
                  </Match>
                  <Match when={canAnswer(review().outcome)}>
                    <SessionAnswer
                      name={name()}
                      outcome={review().outcome}
                      answering={props.answering}
                    />
                  </Match>
                </Switch>
                <AnswerStatus phase={props.answering.phase} />
              </Show>
            </>
          )}
        </Match>
      </Switch>
    </li>
  );
}

/** What agents reported and proposed, with the answers that send them on. */
export function SessionReviewWidget<Session extends ReviewedSession>(props: {
  status: HomeListStatus;
  stale?: boolean;
  sessions: readonly Session[];
  /** Neither waiting nor finished sessions are chosen in the settings. */
  nothingChosen: boolean;
  checkedAt?: Date;
  controls?: JSX.Element;
  onOpenAgents: () => void;
  onRetry: () => void;
  renderSession: (session: Accessor<Session>) => JSX.Element;
}) {
  const actions = (): HomeWidgetAction[] => [
    { label: t('home.open'), onClick: props.onOpenAgents },
  ];
  return (
    <HomeWidgetFrame
      id="session-review"
      checkedAt={props.checkedAt}
      actions={actions()}
      controls={props.controls}
    >
      <Switch>
        <Match when={props.nothingChosen}>
          <HomeWidgetNotice text={t('homeWidgets.nothingChosen')} />
        </Match>
        <Match when={props.status === 'loading'}>
          <Skeleton.Root
            label={t('home.loading')}
            class="flex flex-col gap-3 px-2 py-2"
          >
            <Skeleton.Box class="h-4 w-3/5" />
            <Skeleton.Box class="h-4 w-4/5" />
          </Skeleton.Root>
        </Match>
        <Match when={props.status === 'error'}>
          <HomeListError retry={props.onRetry} />
        </Match>
        <Match when={props.sessions.length === 0}>
          <HomeWidgetNotice
            text={t('homeWidgets.sessionsEmpty')}
            action={{
              label: t('home.sessionsAction'),
              onClick: props.onOpenAgents,
            }}
          />
        </Match>
        <Match when={true}>
          <Show when={props.stale}>
            <p role="status" class="px-2 pb-1 text-xs text-ink-muted">
              {t('home.refreshFailed')}
            </p>
          </Show>
          <ul class="flex flex-col divide-y divide-edge-divider">
            <Key each={props.sessions} by="id">
              {(session) => props.renderSession(session)}
            </Key>
          </ul>
        </Match>
      </Switch>
    </HomeWidgetFrame>
  );
}
