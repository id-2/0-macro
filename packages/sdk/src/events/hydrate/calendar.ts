import { CalendarEvent } from '../../entities/calendar/event';
import type { RoxClient } from '../../utils/client';
import type { RoxEvent } from '../types';

export type CalendarChangeEvent = Extract<
  RoxEvent,
  { event_type: `calendar_event.${string}` }
>;

/** Attach the calendar event handle to a calendar change. */
export function hydrateCalendarEvent(
  client: RoxClient,
  event: CalendarChangeEvent,
) {
  return {
    event_type: event.event_type,
    metadata: event.metadata,
    calendarEvent: CalendarEvent.byId(client, event.metadata.event_id),
  };
}
