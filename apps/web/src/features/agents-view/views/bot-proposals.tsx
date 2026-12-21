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
 * The changes waiting for the user in a bot's direct chat. Renders nothing for
 * any other channel, and while there are none.
 */
export function BotProposals(props: { channelId: string }) {
  const conversations = useAgentConversations(() => props.channelId);
  const conversation = () =>
    queryReadyGate(conversations) ? conversations.data[0] : undefined;
  const working = () =>
    conversation()?.turns.some(
      (turn) => turn.state === 'queued' || turn.state === 'running'
    ) ?? false;
  const proposals = useBotProposals(() => conversation()?.botId, working);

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
  const shown = () => waiting().length > 0 || state.outdated.length > 0;

  return (
    <Show when={shown()}>
      <div class="flex max-h-1/2 shrink-0 flex-col items-center overflow-y-auto px-4 py-3">
        <div class="macro-message-width grid gap-3">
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
      </div>
    </Show>
  );
}
