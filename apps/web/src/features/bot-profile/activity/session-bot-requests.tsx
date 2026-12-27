import { BotProposalList } from '@app/features/agents-view/views/bot-proposals';
import type { TurnState } from '@service-agent-fold/generated/types';
import { createEffect, createMemo, createSignal, on, Show } from 'solid-js';
import { ChatBrowser } from '../browser/chat-browser';
import { useActionRequests } from '../queries/activity';
import { RequestList } from './request-list';

const AT_WORK: ReadonlySet<TurnState> = new Set([
  'starting',
  'running',
  'blocked',
  'stopping',
]);

function Requests(props: {
  botId: string;
  sessionId: string;
  turn: TurnState;
}) {
  const source = useActionRequests(() => props.botId);
  const isWorking = () => AT_WORK.has(props.turn);
  const [stoppedAt, setStoppedAt] = createSignal(0);
  createEffect(
    on(
      isWorking,
      (working) => {
        if (working) return;
        setStoppedAt(Date.now());
        source.requests.retry();
      },
      { defer: true }
    )
  );
  // While a turn runs, what it asks shows as a held call in the conversation.
  // A card here is for what is left once it stopped, by a list read since: an
  // older one may still name what was answered there.
  const requests = createMemo(() =>
    isWorking() || source.readAt() < stoppedAt()
      ? []
      : (source.requests.data() ?? []).filter(
          ({ sessionId }) => sessionId === props.sessionId
        )
  );

  return (
    <div class="hidden max-h-[calc(var(--dvh,1dvh)*40)] min-w-0 gap-3 overflow-y-auto has-[section]:grid">
      <BotProposalList botId={props.botId} working={isWorking()} />
      <RequestList requests={requests()} answer={source.answer} />
    </div>
  );
}

/**
 * What the bot of the conversation on screen waits for its owner to answer:
 * changes to the bot, actions this conversation asked to take, and its browser,
 * which all of a bot's conversations share. Nothing for an agent that isn't the
 * viewer's personal bot.
 */
export function SessionBotRequests(props: {
  botId: string | undefined;
  botName?: string;
  sessionId: string | undefined;
  turn: TurnState;
}) {
  return (
    <Show when={props.botId}>
      {(botId) => (
        <>
          <Show when={props.sessionId}>
            {(sessionId) => (
              <Requests
                botId={botId()}
                sessionId={sessionId()}
                turn={props.turn}
              />
            )}
          </Show>
          <ChatBrowser botId={botId()} botName={props.botName} />
        </>
      )}
    </Show>
  );
}
