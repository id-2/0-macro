import {
  defineQueryFilters,
  NIL_UUID,
  soupInputFromQuery,
} from '@app/features/next-soup/filters/filter-store';
import {
  graphqlTargetFilters,
  literalTree,
} from '@queries/soup/graphql/filter-ast';
import type { SoupInitialInput } from '@service-storage/graphql/generated/graphql';

type QueryFilters = Parameters<typeof defineQueryFilters>;

/** The latest items of the kinds the filters name; no other kind is listed. */
const latest = (limit: number, ...filters: QueryFilters): SoupInitialInput =>
  soupInputFromQuery(defineQueryFilters(...filters), {
    limit,
    sort: { method: 'UPDATED_AT' },
  }).initial;

/**
 * Agent sessions and AI chats. The status strip counts the working agents in
 * the same page, so its size is what that count covers.
 */
export const HOME_SESSIONS_INPUT = latest(
  50,
  { include: { includeAgentSessions: true } },
  { skipTargets: ['cf'] }
);

export const HOME_FILES_INPUT = latest(20, { exclude: { subType: ['task'] } });

export const HOME_CHATS_INPUT = latest(20, {
  include: { channelIsParticipant: [true] },
});

export const HOME_AGENTS_MAIL_INPUT = latest(
  20,
  { include: { includeAgentSessions: true } },
  { skipTargets: ['ef'] }
);

/** The mail in the inbox: received and not done. */
export const HOME_INCOMING_MAIL_INPUT = latest(20, {
  include: { emailDone: false },
  emailView: 'inbox',
});

export const HOME_CRM_INPUT = latest(
  20,
  { include: { crmContactHidden: false } },
  { skipTargets: ['ccf'] }
);

export const HOME_MEETINGS_INPUT = latest(
  20,
  { exclude: { calendarEventId: [NIL_UUID] } },
  { skipTargets: ['callf'] }
);

const NO_OTHER_KIND = latest(20, {});

export const HOME_DATABASES_INPUT: SoupInitialInput = {
  ...NO_OTHER_KIND,
  filters: {
    ...NO_OTHER_KIND.filters,
    ...graphqlTargetFilters({ dbf: literalTree({ include: true }) }),
  },
};
