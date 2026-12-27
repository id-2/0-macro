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

const LISTED_KINDS_INPUT: SoupInitialInput = soupInputFromQuery(
  defineQueryFilters(
    {
      include: { includeAgentSessions: true, crmContactHidden: false },
      exclude: { calendarEventId: [NIL_UUID] },
    },
    { skipTargets: ['df', 'ef', 'chanf', 'cf', 'callf', 'ccf'] }
  ),
  { limit: 100, sort: { method: 'UPDATED_AT' } }
).initial;

/**
 * The latest items of every kind a Home widget lists.
 *
 * Agent sessions, databases, CRM contacts and calendar events stay out of a
 * feed unless its filters ask for them, so each is named here.
 */
export const HOME_BENTO_INPUT: SoupInitialInput = {
  ...LISTED_KINDS_INPUT,
  filters: {
    ...LISTED_KINDS_INPUT.filters,
    ...graphqlTargetFilters({ dbf: literalTree({ include: true }) }),
  },
};
