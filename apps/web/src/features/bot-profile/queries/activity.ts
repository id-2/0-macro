import { isUnnamedOutcome } from '@app/features/agent-activity/core/unnamed-outcomes';
import { createLiveSession } from '@app/features/agent-activity/queries/live-session';
import { conversationState } from '@app/features/agents-view/core/conversation-state';
import { useBotProposals } from '@app/features/agents-view/queries/bot-proposals';
import {
  clause,
  compileGraphqlClause,
  confine,
  graphqlFiltersFromFacetTrees,
} from '@app/features/soup/filters';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import type { AgentSessionEntity } from '@entity';
import { queryClient } from '@queries/client';
import { queryReadyGate } from '@queries/gate';
import { useSoupItemsQuery } from '@queries/soup/items';
import { isAgentActivityCard } from '@rox-one/lexical-core';
import type { FoldedMessage } from '@service-agent-fold/generated/types';
import type {
  ActionRequest,
  ExternalAction,
} from '@service-agent-harness/generated/schemas';
import type { SoupInitialInput } from '@service-storage/graphql/generated/graphql';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import { type Accessor, createMemo } from 'solid-js';
import { actionLine } from '../activity/action-words';
import type { ActivitySource, Read } from '../context/bot-profile-context';
import {
  type ActionDetails,
  type WorkSession,
  type WorkStep,
  withNames,
} from '../core/activity';
import { outcomeOf, read, readOf, send } from './http';
import { botProfileKeys } from './keys';
import { useChannelNames, useRecipientNames } from './permissions';

const HOST = 'agent-harness';

/** A server from before `details` doesn't send them. */
type Detailed = { details?: ActionDetails };

/** A request waits for a person, so it shows soon after the bot asks. */
const REQUESTS_POLL_MS = 10_000;
const ACTIONS_POLL_MS = 30_000;

function requestsQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.requests(botId).queryKey,
    queryFn: ({ signal }) =>
      read<(ActionRequest & Detailed)[]>(
        HOST,
        `/bots/${botId}/action-requests`,
        signal
      ),
    refetchInterval: REQUESTS_POLL_MS,
    refetchOnWindowFocus: true,
  });
}

function externalActionsQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.externalActions(botId).queryKey,
    queryFn: ({ signal }) =>
      read<(ExternalAction & Detailed)[]>(
        HOST,
        `/bots/${botId}/external-actions`,
        signal
      ),
    refetchInterval: ACTIONS_POLL_MS,
  });
}

/** Every session the viewer owns, the unlisted runs of automations included.
 *  The list has no filter by bot, so a bot's own are picked from its pages. */
function ownedSessionsInput(ownerId: string): SoupInitialInput {
  return {
    limit: 100,
    expand: true,
    sortMethod: 'UPDATED_AT',
    filters: graphqlFiltersFromFacetTrees(
      compileGraphqlClause(
        confine({
          asf: clause.and(
            clause.eq('includeAgentSessions', true),
            clause.eq('agentSessionOwnerId', ownerId)
          ),
        })
      )
    ),
  };
}

function workState(session: AgentSessionEntity): WorkSession['state'] {
  const state = conversationState(session.status, session.turnState);
  if (state === 'waiting') return 'waiting';
  if (state !== 'dormant') return 'running';
  return session.turnState === 'failed' ? 'failed' : 'finished';
}

function toWorkSession(session: AgentSessionEntity): WorkSession {
  return {
    id: session.id,
    title: session.name,
    state: workState(session),
    scheduled: session.source === 'routine',
    updatedAt: new Date(
      session.updatedAt ?? session.createdAt ?? 0
    ).toISOString(),
  };
}

/** What the bot asked its owner to approve, and the answer to it. */
export function useActionRequests(botId: Accessor<string>): Pick<
  ActivitySource,
  'requests' | 'answer'
> & {
  /** When the requests were last read. */
  readAt: Accessor<number>;
} {
  const query = useQuery(() => requestsQueryOptions(botId()));
  const recipient = useRecipientNames();
  const channel = useChannelNames();

  return {
    requests: readOf(query, (all) =>
      all
        .filter((request) => request.status === 'pending')
        .map((request) => withNames(request, { recipient, channel }))
    ),
    readAt: () => query.dataUpdatedAt,
    answer: async (requestId, answer) => {
      const id = botId();
      const sent = await send(
        HOST,
        'POST',
        `/bots/${id}/action-requests/${requestId}`,
        { answer }
      );
      await Promise.all([
        queryClient.invalidateQueries({
          queryKey: botProfileKeys.requests(id).queryKey,
        }),
        queryClient.invalidateQueries({
          queryKey: botProfileKeys.externalActions(id).queryKey,
        }),
      ]);
      return outcomeOf(sent);
    },
  };
}

export function useActivitySource(botId: Accessor<string>): ActivitySource {
  const userId = useUserId();
  const { requests, answer } = useActionRequests(botId);
  const actions = useQuery(() => externalActionsQueryOptions(botId()));
  const recipient = useRecipientNames();
  const proposals = useBotProposals(botId, () => false);
  const sessions = useSoupItemsQuery(() => {
    const owner = userId();
    return owner ? ownedSessionsInput(owner) : undefined;
  });
  const work = createMemo(() =>
    queryReadyGate(sessions)
      ? sessions.data.entities.flatMap((entity) =>
          entity.type === 'agent_session' && entity.botId === botId()
            ? [toWorkSession(entity)]
            : []
        )
      : undefined
  );

  return {
    requests,
    answer,
    actions: readOf(actions, (all) =>
      all.map((action) => ({
        ...action,
        summary: actionLine(action, recipient),
      }))
    ),
    sessions: {
      status: () => {
        if (work()) return 'ready';
        return sessions.error ? 'failed' : 'loading';
      },
      data: work,
      retry: () => fireAndForget(sessions.refetch(), 'bot-profile'),
    },
    hasOlder: () => sessions.hasNextPage,
    loadingOlder: () => sessions.isFetchingNextPage,
    loadOlder: () => fireAndForget(sessions.fetchNextPage(), 'bot-profile'),
    proposalCount: () =>
      queryReadyGate(proposals) ? proposals.data.length : 0,
  };
}

/** The steps of every reply in a session, first to last. */
function sessionSteps(messages: readonly FoldedMessage[]): WorkStep[] {
  return messages.flatMap((message) =>
    message.segments
      .flatMap((segment) => segment.rows)
      .filter((row) => !isAgentActivityCard(row.card) && !isUnnamedOutcome(row))
      .map((row) => ({
        id: `${message.key}:${row.id}`,
        label: row.detail ? `${row.label} ${row.detail}` : row.label,
        status: row.status,
      }))
  );
}

export function useWorkSteps(sessionId: Accessor<string>): Read<WorkStep[]> {
  const live = createLiveSession(sessionId);
  const steps = createMemo(() => sessionSteps(live.messages()));

  return {
    status: () => {
      if (live.failed() || live.denied()) return 'failed';
      return live.loaded() ? 'ready' : 'loading';
    },
    data: () => (live.loaded() ? steps() : undefined),
    retry: live.retry,
  };
}
