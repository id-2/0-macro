import { conversationState } from '@app/features/agents-view/core/conversation-state';
import { HOME_CRM_INPUT } from '@app/features/home/queries/home-widget-inputs';
import {
  type HomeEntities,
  useHomeEntities,
  useMyOpenTasks,
} from '@app/features/home/queries/use-home-lists';
import {
  defineQueryFilters,
  soupInputFromQuery,
} from '@app/features/next-soup/filters/filter-store';
import { reviewsSoupInput } from '@app/features/reviews-view/queries/use-reviews-query';
import { DEFAULT_REVIEWS_FILTERS } from '@app/features/reviews-view/reviews-types';
import { displayAgentSessionTitle, t } from '@app/lib/i18n';
import { blockNameToDefaultFile } from '@core/constant/allBlocks';
import { fireAndForget } from '@core/util/fireAndForget';
import { type EntityData, getTaskDueDate } from '@entity';
import type { TaskEntityWithProperties } from '@entity/types/entity';
import { useGithubLinkStatusQuery } from '@queries/auth/github-link';
import { queryReadyGate } from '@queries/gate';
import { startOfDay, subWeeks } from 'date-fns';
import { type Accessor, createMemo } from 'solid-js';
import { match } from 'ts-pattern';
import type { BriefContext } from '../context/brief-context';
import {
  agentReason,
  type BriefReason,
  type BriefSection,
  type BriefSourceId,
  callReason,
  channelReason,
  newsSince,
  taskReason,
  updatedReason,
} from '../core/brief';
import { failedStatus } from './access-refusal';

/** Enough rows of one source for its most pressing ones to be among them. */
const PAGE = 50;

/** For the lists of what the person has not seen: not the preview projection. */
export const READS_SEEN_STATE = {};

type QueryFilters = Parameters<typeof defineQueryFilters>;

const latest = (...filters: QueryFilters) =>
  soupInputFromQuery(defineQueryFilters(...filters), {
    limit: PAGE,
    sort: { method: 'UPDATED_AT' },
  }).initial;

const isoTime = (entity: EntityData): string | undefined =>
  entity.updatedAt ? new Date(entity.updatedAt).toISOString() : undefined;

/** One of the day's moments, which changes only when the day does. */
export const createDay = (context: BriefContext, moment: (now: Date) => Date) =>
  createMemo(() => moment(context.now()), undefined, {
    equals: (previous, next) => previous.getTime() === next.getTime(),
  });

const entityTitle = (entity: EntityData): string =>
  match(entity)
    .with({ type: 'agent_session' }, ({ name }) =>
      displayAgentSessionTitle(name)
    )
    // An unnamed call outside a channel is listed under its file name.
    .with({ type: 'call', name: blockNameToDefaultFile('call') }, () =>
      t('meetings.call')
    )
    .otherwise(({ name }) => name);

/** The rows of an entity list that have a reason to be in the brief. */
export function entitySection(
  context: BriefContext,
  source: BriefSourceId,
  list: HomeEntities,
  reasonFor: (entity: EntityData) => BriefReason | undefined
): BriefSection {
  // The lists are sorted by what makes a row news, so a last row that has no
  // reason to be listed means the rows after it have none either.
  const hasMore = createMemo(() => {
    const last = list.entities().at(-1);
    return list.hasMore() && last !== undefined && Boolean(reasonFor(last));
  });
  const items = createMemo(() =>
    list.entities().flatMap((entity) => {
      const reason = reasonFor(entity);
      if (!reason) return [];
      return [
        {
          id: `${source}:${entity.id}`,
          source,
          title: entityTitle(entity),
          from:
            entity.type === 'email'
              ? entity.senderName || entity.senderEmail
              : undefined,
          reason,
          at: isoTime(entity),
          open: () => context.openEntity(entity),
        },
      ];
    })
  );
  return {
    source,
    get status() {
      const status = list.status();
      return status === 'error' ? failedStatus(list.failure()) : status;
    },
    get items() {
      return items();
    },
    get hasMore() {
      return hasMore();
    },
    get fetching() {
      return list.fetching();
    },
    get stale() {
      return list.stale();
    },
    retry: list.retry,
  };
}

export function useTasksSection(context: BriefContext): BriefSection {
  // Earliest first, so the overdue tasks are on the page however many there are.
  const tasks = useMyOpenTasks(context.userId, [{ id: 'due_date_earliest' }]);
  const today = createDay(context, startOfDay);
  return entitySection(context, 'tasks', tasks, (entity) =>
    taskReason(getTaskDueDate(entity as TaskEntityWithProperties), today())
  );
}

const CHANNELS_INPUT = latest({
  include: { channelIsParticipant: [true], channelSeen: false },
});

export function useChannelsSection(context: BriefContext): BriefSection {
  const channels = useHomeEntities(
    () => CHANNELS_INPUT,
    () => (entity) => entity.type === 'channel',
    { graphqlProjection: 'channel-list' }
  );
  return entitySection(context, 'channels', channels, (entity) => {
    if (entity.type !== 'channel') return undefined;
    const states = (of: readonly { state: string }[] | undefined) =>
      (of ?? []).map(({ state }) => state);
    return channelReason({
      isDirect: entity.channelType === 'direct_message',
      mentions: states(entity.unreadMentions),
      messages: states(entity.unreadNotifications),
    });
  });
}

export function useAgentsSection(context: BriefContext): BriefSection {
  const input = createMemo(() => {
    const userId = context.userId();
    return userId
      ? latest({ include: { agentSessionOwnerId: [userId] } })
      : undefined;
  });
  const sessions = useHomeEntities(
    input,
    () => (entity) =>
      entity.type === 'agent_session' &&
      !entity.archivedAt &&
      (entity.visibility ?? 'listed') === 'listed'
  );
  const since = createDay(context, newsSince);
  return entitySection(context, 'agents', sessions, (entity) =>
    entity.type === 'agent_session'
      ? agentReason(
          {
            state: conversationState(entity.status, entity.turnState),
            failed: entity.turnState === 'failed',
            updatedAt: isoTime(entity),
          },
          since()
        )
      : undefined
  );
}

const CALLS_INPUT = latest({}, { skipTargets: ['callf'] });

export function useCallsSection(context: BriefContext): BriefSection {
  const calls = useHomeEntities(
    () => CALLS_INPUT,
    () => (entity) => entity.type === 'call'
  );
  const since = createDay(context, newsSince);
  return entitySection(context, 'calls', calls, (entity) =>
    entity.type === 'call'
      ? callReason(
          {
            missed: entity.status === 'MISSED',
            isActive: entity.isActive,
            updatedAt: isoTime(entity),
          },
          since()
        )
      : undefined
  );
}

/** How far back something unread still counts as news, as on Home. */
export const twoWeeksAgo = (now: Date) => subWeeks(startOfDay(now), 2);

export function useDocumentsSection(context: BriefContext): BriefSection {
  const recent = createDay(context, twoWeeksAgo);
  const input = createMemo(() =>
    latest({
      include: {
        documentSeen: false,
        documentUpdatedAt: { gte: recent().toISOString() },
      },
      exclude: { subType: ['task'] },
    })
  );
  const documents = useHomeEntities(
    input,
    () => (entity) => entity.type === 'document',
    READS_SEEN_STATE
  );
  return entitySection(context, 'documents', documents, () => ({
    kind: 'unread',
  }));
}

const PROJECTS_INPUT = latest({ include: { initiativeSeen: false } });

export function useProjectsSection(context: BriefContext): BriefSection {
  const projects = useHomeEntities(
    () => PROJECTS_INPUT,
    () => (entity) => entity.type === 'initiative',
    READS_SEEN_STATE
  );
  return entitySection(context, 'projects', projects, () => ({
    kind: 'unread',
  }));
}

export function useCrmSection(context: BriefContext): BriefSection {
  const records = useHomeEntities(
    () => HOME_CRM_INPUT,
    () => (entity) =>
      entity.type === 'crm_company' || entity.type === 'crm_contact'
  );
  const since = createDay(context, newsSince);
  return entitySection(context, 'crm', records, (entity) =>
    updatedReason(isoTime(entity), since())
  );
}

/** Pull requests that wait for the person's review on GitHub. */
export function useReviewsSection(context: BriefContext): BriefSection {
  const github = useGithubLinkStatusQuery();
  const link = () => (queryReadyGate(github) ? github.data : undefined);
  const viewer: Accessor<string | undefined> = createMemo(() =>
    link()?.status === 'linked' ? link()?.userId : undefined
  );
  const input = createMemo(() => {
    const viewerGithubUserId = viewer();
    return viewerGithubUserId
      ? reviewsSoupInput('recently_updated', {
          scope: 'review_requests',
          filters: DEFAULT_REVIEWS_FILTERS,
          viewerGithubUserId,
        })
      : undefined;
  });
  const reviews = useHomeEntities(
    input,
    () => (entity) => entity.type === 'foreign',
    { showSupportedForeignEntities: true }
  );
  const section = entitySection(context, 'reviews', reviews, () => ({
    kind: 'review',
  }));
  return {
    source: 'reviews',
    get status() {
      const account = link();
      if (!account) {
        return github.isError ? failedStatus(github.error) : 'loading';
      }
      if (account.status !== 'linked') return 'not_connected';
      // The auth service can answer without the id the list is asked by.
      return viewer() ? section.status : 'error';
    },
    get items() {
      return section.items;
    },
    get hasMore() {
      return section.hasMore;
    },
    get fetching() {
      return github.isFetching || section.fetching;
    },
    get stale() {
      return section.stale;
    },
    retry: () => {
      if (viewer()) section.retry();
      else fireAndForget(github.refetch(), 'daily-brief');
    },
  };
}
