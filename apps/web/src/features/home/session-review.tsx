import { conversationState } from '@app/features/agents-view/core/conversation-state';
import { t } from '@app/lib/i18n';
import type { EntityData } from '@entity';
import { queryReadyGate } from '@queries/gate';
import type { HomeWidgetState } from '@service-auth/generated/schemas';
import { createMemo, createSignal } from 'solid-js';
import { v7 as uuidv7 } from 'uuid';
import {
  type ReviewedSession,
  SessionReviewCard,
  type SessionReviewState,
  SessionReviewWidget,
} from './bento/widgets/SessionReviewWidget';
import { useHomeSurface, useWidgetState } from './context/home-surface-context';
import { answerPhase, toReview } from './core/session-answer';
import { type SessionOutcome, stepList } from './core/session-outcome';
import { useHomeNavigation } from './home-navigation';
import { HOME_SESSIONS_INPUT } from './queries/home-widget-inputs';
import {
  isRefused,
  type SessionAnswer,
  useAnswerSession,
  useSessionReviewQuery,
} from './queries/session-outcomes';
import { useHomeEntities } from './queries/use-home-lists';
import { useWidgetSetup, WidgetSetupButton } from './widget-setup';

const ID = 'session-review';

type SessionRow = ReviewedSession & {
  /** Changes with the session, so its outcome is read again. */
  revision: string;
  entity: EntityData;
};

/** A session that ended its turn or waits; one at work has nothing to review. */
function sessionRow(entity: EntityData): SessionRow[] {
  if (entity.type !== 'agent_session') return [];
  const state = conversationState(entity.status, entity.turnState);
  if (state !== 'waiting' && state !== 'dormant') return [];
  const time = entity.updatedAt
    ? new Date(entity.updatedAt).getTime()
    : undefined;
  return [
    {
      id: entity.id,
      name: entity.name,
      waiting: state === 'waiting',
      time,
      revision: `${time ?? ''}:${entity.turnState ?? ''}`,
      entity,
    },
  ];
}

const isAgentSession = (entity: EntityData) => entity.type === 'agent_session';

/** The words the agent is sent with a comment, and the steps it is about. */
function commentPrompt(outcome: SessionOutcome, comment: string): string {
  // Steps the person did not see in full are not repeated as if they had.
  return outcome.nextSteps.length === 0 || outcome.tooManySteps
    ? comment
    : t('homeWidgets.changePrompt', {
        comment,
        steps: stepList(outcome.nextSteps),
      });
}

function ConnectedSessionCard(props: {
  session: SessionRow;
  nextSteps: boolean;
  onOpen: () => void;
}) {
  const surface = useHomeSurface();
  const review = useSessionReviewQuery(
    () => props.session.id,
    () => props.session.revision
  );
  const answer = useAnswerSession();
  const [comment, setComment] = createSignal<string>();
  let lastAnswer: SessionAnswer | undefined;

  const state = createMemo((): SessionReviewState => {
    // Access can be taken away while an earlier result is still kept.
    if (review.isError && isRefused(review.error))
      return { status: 'no_access' };
    if (queryReadyGate(review)) return { status: 'ready', ...review.data };
    return { status: review.isError ? 'error' : 'loading' };
  });
  const outcome = () => {
    const known = state();
    return known.status === 'ready' ? known.outcome : undefined;
  };

  const send = (
    decision: SessionAnswer['decision'],
    write: (outcome: SessionOutcome) => string
  ) => {
    const known = outcome();
    if (!known?.messageKey || answer.isPending) return;
    const prompt = write(known);
    const again =
      lastAnswer?.messageKey === known.messageKey &&
      lastAnswer.prompt === prompt;
    lastAnswer = {
      sessionId: props.session.id,
      messageKey: known.messageKey,
      decision,
      prompt,
      actionId: again && lastAnswer ? lastAnswer.actionId : uuidv7(),
    };
    surface.count(ID, decision);
    answer.mutate(lastAnswer, {
      onSuccess: (result) => {
        if (result === 'sent') setComment(undefined);
      },
    });
  };

  return (
    <SessionReviewCard
      session={props.session}
      review={state()}
      nextSteps={props.nextSteps}
      answering={{
        phase: answerPhase(
          {
            status: answer.status,
            result: answer.data,
            messageKey: answer.variables?.messageKey,
          },
          outcome()
        ),
        comment: comment(),
        onComment: setComment,
        onApprove: () =>
          send('approve', ({ nextSteps }) =>
            t('homeWidgets.approvePrompt', { steps: stepList(nextSteps) })
          ),
        onSendComment: () => {
          const text = comment()?.trim();
          if (text)
            send('request_change', (known) => commentPrompt(known, text));
        },
      }}
      onOpen={props.onOpen}
      onRetry={() => review.refetch()}
    />
  );
}

export function ConnectedSessionReviewWidget() {
  const navigation = useHomeNavigation();
  const surface = useHomeSurface();
  const setup = useWidgetSetup();
  const settings = () => setup.settings()?.sessions;
  const list = useHomeEntities(
    () => HOME_SESSIONS_INPUT,
    () => isAgentSession
  );
  const nothingChosen = () => {
    const chosen = settings();
    return Boolean(chosen && !chosen.waiting && !chosen.finished);
  };
  const sessions = createMemo(() => {
    const chosen = settings();
    return chosen ? toReview(list.entities().flatMap(sessionRow), chosen) : [];
  });
  const status = () => (settings() ? list.status() : 'loading');

  useWidgetState(
    ID,
    createMemo((): HomeWidgetState | undefined => {
      const now = status();
      if (now !== 'ready') return now === 'error' ? 'error' : undefined;
      return sessions().length > 0 ? 'ready' : 'empty';
    })
  );

  const open = (session: SessionRow) => {
    surface.count(ID, 'open_item');
    navigation.openEntity(session.entity);
  };

  return (
    <SessionReviewWidget
      status={status()}
      stale={list.stale()}
      sessions={sessions()}
      nothingChosen={nothingChosen()}
      checkedAt={list.checkedAt()}
      onOpenAgents={() => navigation.openSection('agents')}
      onRetry={list.retry}
      renderSession={(session) => (
        <ConnectedSessionCard
          session={session()}
          nextSteps={settings()?.nextSteps ?? true}
          onOpen={() => open(session())}
        />
      )}
      controls={
        <WidgetSetupButton
          id={ID}
          setup={setup}
          rows={settings()?.rows}
          onRows={(rows) => ({ sessions: { rows } })}
          parts={(save) => [
            {
              label: 'homeWidgets.showWaiting',
              checked: settings()?.waiting ?? true,
              onChange: (waiting) => save({ sessions: { waiting } }),
            },
            {
              label: 'homeWidgets.showFinished',
              checked: settings()?.finished ?? true,
              onChange: (finished) => save({ sessions: { finished } }),
            },
            {
              label: 'homeWidgets.showNextSteps',
              checked: settings()?.nextSteps ?? true,
              onChange: (nextSteps) => save({ sessions: { nextSteps } }),
            },
          ]}
        />
      }
    />
  );
}
