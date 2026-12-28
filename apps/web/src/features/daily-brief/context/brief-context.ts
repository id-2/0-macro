import type { EntityData } from '@entity';
import type { Accessor } from 'solid-js';

export type BriefMeetingTarget = {
  eventId: string;
  occurrenceKey: string;
  start: string;
  allDay: boolean;
};

/** Who a brief is for, when, and how its rows open what they are about. */
export type BriefContext = {
  userId: Accessor<string | undefined>;
  now: Accessor<Date>;
  openEntity: (entity: EntityData) => void;
  openMeeting: (target: BriefMeetingTarget) => void;
  openExternalChat: (chatId: string) => void;
};
