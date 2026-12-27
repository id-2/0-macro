import { agentConversationsKey } from '@app/features/agent-conversations/queries/conversations';
import { ThrownResultError, throwOnErr } from '@core/util/result';
import { statusError } from '@core/util/safeFetch';
import { invalidateAgents } from '@queries/agents/agents';
import { queryClient } from '@queries/client';
import { dssFetch } from '@service-storage/client';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { BotEdit, BotProposal } from '../core/bot-proposal';

/** While the bot works, which is when it proposes something. */
const ACTIVE_POLL_MS = 5_000;
/** Otherwise another chat or a routine may have proposed something. */
const IDLE_POLL_MS = 30_000;

const BOT_PROPOSALS_KEY = ['bot-proposals'] as const;

// Cached on the query past unmount; module scope keeps hook state out of it.
function botProposalsQueryOptions(botId: string | undefined, working: boolean) {
  return queryOptions({
    queryKey: [...BOT_PROPOSALS_KEY, botId],
    queryFn: ({ signal }) =>
      throwOnErr(() =>
        dssFetch<BotProposal[]>(
          `/bots/proposals?bot_id=${encodeURIComponent(botId ?? '')}`,
          { method: 'GET', signal }
        )
      ),
    refetchInterval: working ? ACTIVE_POLL_MS : IDLE_POLL_MS,
    refetchOnWindowFocus: true,
    enabled: botId !== undefined,
  });
}

/** The changes waiting for the user in this bot's chat. */
export function useBotProposals(
  botId: Accessor<string | undefined>,
  working: Accessor<boolean>
) {
  return useQuery(() => botProposalsQueryOptions(botId(), working()));
}

export type ProposalAnswer = {
  proposal: BotProposal;
  answer: 'apply' | 'reject';
};

export type ProposalOutcome =
  | { type: 'answered' }
  /** `current` when the bot was changed after the proposal was made. */
  | { type: 'refused'; message: string; current?: BotEdit };

type RefusalBody = { message: string; current?: BotEdit | null };

async function answerProposal({
  proposal,
  answer,
}: ProposalAnswer): Promise<ProposalOutcome> {
  let refusal: RefusalBody | undefined;
  const result = await dssFetch<BotProposal>(
    `/bots/proposals/${proposal.id}/${answer}`,
    {
      method: 'POST',
      errorResponseHandler: async (response) => {
        if (response.status === 409) refusal = await response.json();
        return statusError(response.status);
      },
    }
  );
  if (result.isOk()) return { type: 'answered' };
  if (!refusal) throw new ThrownResultError(result.error);

  return {
    type: 'refused',
    message: refusal.message,
    current: refusal.current ?? undefined,
  };
}

/** Apply or reject a proposal, then read the bots it may have changed. */
export function useAnswerBotProposal(
  channelId: Accessor<string | undefined>,
  onOutcome: (answered: ProposalAnswer, outcome: ProposalOutcome) => void
) {
  return useMutation(() => ({
    mutationFn: answerProposal,
    onSuccess: async (outcome: ProposalOutcome, answered: ProposalAnswer) => {
      const chat = channelId();
      onOutcome(answered, outcome);
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: BOT_PROPOSALS_KEY }),
        chat &&
          queryClient.invalidateQueries({
            queryKey: agentConversationsKey(chat),
          }),
        invalidateAgents(),
      ]);
    },
  }));
}
