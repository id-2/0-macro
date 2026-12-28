import { useCalendarSources } from '@app/features/calendar/hooks/use-calendar-sources';
import {
  type CalendarEvent,
  TEAM_OOO_SOURCE_ID,
} from '@app/features/calendar/types';
import { useCalendarPreferences } from '@app/features/calendar/utils/preferences';
import { agendaCalendarEvents } from '@app/features/meetings/queries/upcoming-calendar-events';
import { calendarStoppedSyncing } from '@core/email-link/consent';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  createCalendarOccurrenceQueryRange,
  useCalendarOccurrencesQuery,
} from '@queries/calendar/occurrences';
import { useEmailLinksQuery } from '@queries/email/link';
import { queryReadyGate } from '@queries/gate';
import type { Link } from '@service-email/generated/schemas';
import { addDays, startOfDay } from 'date-fns';
import { createMemo } from 'solid-js';
import type { BriefContext } from '../context/brief-context';
import {
  type BriefSection,
  INVITATION_DAYS,
  meetingReason,
} from '../core/brief';
import { failedStatus } from './access-refusal';

/** The person's own events: no teammate's, no focus time, no birthdays. */
const isOwnMeeting = (event: CalendarEvent) =>
  (event.eventType ?? 'default') === 'default' &&
  !event.teamProjection &&
  !event.sourceCalendarIds.includes(TEAM_OOO_SOURCE_ID);

const awaitsAnswer = (event: CalendarEvent) =>
  event.attendees.some(
    (person) =>
      person.isSelf &&
      !person.isOrganizer &&
      person.responseStatus === 'needs_action'
  );

/** A calendar whose events no longer arrive until its owner reconnects it. */
const hasStopped = (link: Link) =>
  calendarStoppedSyncing(link) ||
  (link.needs_reauth && link.has_calendar_data && !link.calendar_disabled);

export function useMeetingsSection(context: BriefContext): BriefSection {
  const [preferences] = useCalendarPreferences();
  const { calendarsQuery, sourceById, sourcesReady } = useCalendarSources();
  const isSourceVisible = (id: string) =>
    !preferences.hiddenSourceIds.includes(id);

  const today = createMemo(() => startOfDay(context.now()).getTime());
  const range = createMemo(() =>
    createCalendarOccurrenceQueryRange(
      new Date(today()),
      addDays(today(), INVITATION_DAYS)
    )
  );
  const query = useCalendarOccurrencesQuery(
    () => ({ userId: context.userId(), range: range() }),
    () => ({ enabled: Boolean(context.userId()) })
  );
  const answered = () => !query.isPlaceholderData && queryReadyGate(query);

  const events = createMemo(() => {
    if (query.isPlaceholderData || !queryReadyGate(query)) return [];
    return agendaCalendarEvents(query.data.items, {
      sourceById: sourceById(),
      isSourceVisible,
    }).filter(isOwnMeeting);
  });
  const items = createMemo(() =>
    events().flatMap((event) => {
      const reason = meetingReason(
        {
          start: event.start,
          end: event.end,
          allDay: event.allDay,
          awaitsAnswer: awaitsAnswer(event),
        },
        context.now()
      );
      if (!reason) return [];
      return [
        {
          id: `meetings:${event.id}`,
          source: 'meetings' as const,
          title: event.title,
          reason,
          open: () => context.openMeeting(event),
        },
      ];
    })
  );
  const links = useEmailLinksQuery();
  const missesCalendar = () =>
    queryReadyGate(links) &&
    links.data.links.some(
      (link) => link.rox_id === context.userId() && hasStopped(link)
    );
  const hasNoCalendar = () =>
    queryReadyGate(calendarsQuery) && calendarsQuery.data.length === 0;

  return {
    source: 'meetings',
    get status() {
      if (hasNoCalendar()) return 'not_connected';
      if (answered() && sourcesReady()) return 'ready';
      return query.isError ? failedStatus(query.error) : 'loading';
    },
    get items() {
      return items();
    },
    hasMore: false,
    get fetching() {
      return query.isFetching;
    },
    get stale() {
      return answered() && (query.isError || missesCalendar());
    },
    retry: () => {
      fireAndForget(query.refetch(), 'daily-brief');
      if (missesCalendar()) fireAndForget(links.refetch(), 'daily-brief');
    },
  };
}
