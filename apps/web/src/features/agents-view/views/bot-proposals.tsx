import { useAgentConversations } from '@app/features/agent-conversations/queries/conversations';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { queryReadyGate } from '@queries/gate';
import { For, Show } from 'solid-js';
import { createStore } from 'solid-js/store';
import {
  BotProposalCard,
  OutdatedProposalCard,
} from '../components/bot-proposal-card';
import type { BotEdit, BotProposal } from '../core/bot-proposal';
import {
  type ProposalAnswer,
  type ProposalOutcome,
  useAnswerBotProposal,
  useBotProposals,
} from '../queries/bot-proposals';

type OutdatedProposal = { proposal: BotProposal; current: BotEdit };

/**
 * The changes to a bot that wait for its owner, with the answer to each.
 * `empty:hidden`: takes no room while there are none.
 */
export function BotProposalList(props: {
  botId: string | undefined;
  /** The bot's chat, whose controls an answer may change. */
  channelId?: string;
  /** Whether the bot is at work, which is when it proposes something. */
  working?: boolean;
}) {
  const proposals = useBotProposals(
    () => props.botId,
    () => props.working ?? false
  );

  // The server closes an outdated proposal, so it leaves the list; the user
  // still has to see why nothing was applied.
  const [state, setState] = createStore<{
    outdated: OutdatedProposal[];
    refusals: Record<string, string>;
  }>({ outdated: [], refusals: {} });

  const onOutcome = (answered: ProposalAnswer, outcome: ProposalOutcome) => {
    if (outcome.type === 'answered') return;
    const { proposal } = answered;
    const { current, message } = outcome;
    if (current) setState('outdated', (all) => [...all, { proposal, current }]);
    else setState('refusals', proposal.id, message);
  };
  const answering = useAnswerBotProposal(() => props.channelId, onOutcome);

  const answer = (proposal: BotProposal, answer: ProposalAnswer['answer']) =>
    answering.mutate(
      { proposal, answer },
      { onError: () => toast.failure(t('botProposals.failed')) }
    );
  const dismiss = (id: string) =>
    setState('outdated', (all) =>
      all.filter(({ proposal }) => proposal.id !== id)
    );

  const waiting = () => (queryReadyGate(proposals) ? proposals.data : []);

  return (
    <div class="grid min-w-0 gap-3 empty:hidden">
      <For each={state.outdated}>
        {(outdated) => (
          <OutdatedProposalCard
            proposal={outdated.proposal}
            current={outdated.current}
            onDismiss={() => dismiss(outdated.proposal.id)}
          />
        )}
      </For>
      <For each={waiting()}>
        {(proposal) => (
          <BotProposalCard
            proposal={proposal}
            answering={answering.isPending}
            refusal={state.refusals[proposal.id]}
            onApply={() => answer(proposal, 'apply')}
            onReject={() => answer(proposal, 'reject')}
          />
        )}
      </For>
    </div>
  );
}

/**
 * The changes waiting for the user in a bot's direct chat. Renders nothing for
 * any other channel.
 */
export function BotProposals(props: { channelId: string }) {
  const conversations = useAgentConversations(() => props.channelId);
  const conversation = () =>
    queryReadyGate(conversations) ? conversations.data[0] : undefined;
  const working = () =>
    conversation()?.turns.some(
      (turn) => turn.state === 'queued' || turn.state === 'running'
    ) ?? false;

  return (
    <Show when={conversation()?.botId}>
      {(botId) => (
        <div class="pointer-events-auto flex max-h-[calc(var(--dvh,1dvh)*40)] shrink-0 flex-col items-center overflow-y-auto px-4 has-[section]:py-3">
          <div class="macro-message-width">
            <BotProposalList
              botId={botId()}
              channelId={props.channelId}
              working={working()}
            />
          </div>
        </div>
      )}
    </Show>
  );
}
