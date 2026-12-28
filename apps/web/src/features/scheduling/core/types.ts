import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';

export type SchedulingMode = 'individual' | 'collective' | 'roundRobin';
export type TimeWindow = { start: string; end: string };
export type WeeklyDay = {
  day: number;
  windows: TimeWindow[];
  /** Editor-only time-off annotations; omitted from API requests. */
  unavailableWindows?: TimeWindow[] | null;
};
export type DateOverride = {
  date: string;
  windows: TimeWindow[];
  /** Editor-only time-off annotations; omitted from API requests. */
  unavailableWindows?: TimeWindow[] | null;
};
/** Legacy gap inference can materialize more fragments than the bookable ranges. */
export const MAX_UNAVAILABLE_WINDOWS = 32;
export type AvailabilitySchedule = {
  id: string;
  name: string;
  timeZone: string;
  weekly: WeeklyDay[];
  overrides: DateOverride[];
};
export type BookingQuestion = { id: string; label: string; required: boolean };
export type EventType = {
  id: string;
  title: string;
  slug: string;
  description: string;
  durationMinutes: number;
  location: string;
  /** Create a Macro call and attach its join link when someone books. */
  roxCall: boolean;
  googleMeet: boolean;
  /**
   * Connected inbox whose primary calendar takes this personal link's
   * bookings and sends their invitations; null books on the primary inbox.
   */
  emailLinkId?: string | null;
  enabled: boolean;
  scheduleId: string;
  mode: SchedulingMode;
  hosts: string[];
  beforeMinutes: number;
  afterMinutes: number;
  noticeMinutes: number;
  horizonDays: number;
  intervalMinutes: number;
  dailyLimit: number | null;
  requiresConfirmation: boolean;
  questions: BookingQuestion[];
};

export type EventValidationIssue = {
  field:
    | 'description'
    | 'location'
    | 'title'
    | 'slug'
    | 'durationMinutes'
    | 'hosts'
    | 'scheduleId'
    | 'emailLinkId'
    | 'intervalMinutes'
    | 'horizonDays'
    | 'beforeMinutes'
    | 'afterMinutes'
    | 'noticeMinutes'
    | 'dailyLimit'
    | 'questions';
  message: string;
  questionId?: string;
};

export const DEFAULT_BOOKING_RULES = {
  beforeMinutes: 0,
  afterMinutes: 0,
  noticeMinutes: 120,
  horizonDays: 60,
  intervalMinutes: 30,
  dailyLimit: null,
} satisfies Pick<
  EventType,
  | 'beforeMinutes'
  | 'afterMinutes'
  | 'noticeMinutes'
  | 'horizonDays'
  | 'intervalMinutes'
  | 'dailyLimit'
>;
export type SchedulingProfile = {
  id: string;
  name: string;
  description: string;
  schedules: AvailabilitySchedule[];
  defaultScheduleId?: string | null;
  eventTypes: EventType[];
  revision: number;
};

/** Persist bookable windows only; time-off annotations belong to the local draft. */
export function schedulingProfileForSave(profile: SchedulingProfile) {
  return {
    ...profile,
    schedules: profile.schedules.map((schedule) => ({
      ...schedule,
      weekly: schedule.weekly.map(({ day, windows }) => ({ day, windows })),
      overrides: schedule.overrides.map(({ date, windows }) => ({
        date,
        windows,
      })),
    })),
  };
}
export type SchedulingScope = {
  id: string;
  name: string;
  teamId?: string;
  /** May change booking links, schedules, and the booking page. */
  canEdit: boolean;
  /** May cancel, reschedule, and record attendance for any host's bookings. */
  canManageBookings: boolean;
};
export type SchedulingMember = { id: string; name: string; email: string };
export type BookingAttendance =
  | 'unknown'
  | 'attended'
  | 'guestNoShow'
  | 'hostNoShow';
export type Booking = {
  id: string;
  eventTypeId: string;
  title: string;
  name: string;
  email: string;
  startsAt: string;
  endsAt: string;
  timeZone: string;
  hosts: string[];
  status: 'pending' | 'confirmed' | 'cancelled' | 'processing' | 'failed';
  attendance: BookingAttendance;
  rescheduleCount: number;
  rescheduledAt: string | null;
  /** Set when Macro stopped trying to update the host's calendar. */
  abandonedAt?: string | null;
  location: string;
  answers: Record<string, string>;
  questionLabels?: Record<string, string>;
};
export type PublicEvent = Pick<
  EventType,
  | 'id'
  | 'title'
  | 'slug'
  | 'description'
  | 'durationMinutes'
  | 'location'
  | 'roxCall'
  | 'googleMeet'
  | 'questions'
  | 'requiresConfirmation'
  | 'mode'
>;
export type PublicProfile = {
  id: string;
  name: string;
  description: string;
  eventTypes: PublicEvent[];
};
/** The visitor's dates in a range that have a start time. */
export type AvailableDays = {
  /** Dates with a start time (YYYY-MM-DD in the visitor's zone), earliest first. */
  days: string[];
  /** The last date the link's booking horizon reaches: no later date has times. */
  bookableThrough: string;
};
export type BookingRequest = {
  startsAt: string;
  name: string;
  email: string;
  timeZone: string;
  answers: Record<string, string>;
  requestId: string;
};
export type BookingReceipt = {
  booking: Booking;
  token: string;
  scheduleTimeZone: string;
};
export const WEEKDAYS = [
  'Sunday',
  'Monday',
  'Tuesday',
  'Wednesday',
  'Thursday',
  'Friday',
  'Saturday',
];

const WEEKDAY_LONG_KEYS = [
  'scheduling.weekdayLongSun',
  'scheduling.weekdayLongMon',
  'scheduling.weekdayLongTue',
  'scheduling.weekdayLongWed',
  'scheduling.weekdayLongThu',
  'scheduling.weekdayLongFri',
  'scheduling.weekdayLongSat',
] as const;

const WEEKDAY_SHORT_KEYS = [
  'scheduling.weekdayShortSun',
  'scheduling.weekdayShortMon',
  'scheduling.weekdayShortTue',
  'scheduling.weekdayShortWed',
  'scheduling.weekdayShortThu',
  'scheduling.weekdayShortFri',
  'scheduling.weekdayShortSat',
] as const;

export function weekdayLong(day: number): string {
  const key = WEEKDAY_LONG_KEYS[day];
  return key ? t(key) : (WEEKDAYS[day] ?? '');
}

export function weekdayShort(day: number): string {
  const key = WEEKDAY_SHORT_KEYS[day];
  return key ? t(key) : (WEEKDAYS[day] ?? '').slice(0, 3);
}

export function newSchedule(timeZone: string): AvailabilitySchedule {
  return {
    id: crypto.randomUUID(),
    name: t('scheduling.workingHoursDefaultName'),
    timeZone,
    weekly: WEEKDAYS.map((_, day) => ({
      day,
      windows: day > 0 && day < 6 ? [{ start: '09:00', end: '17:00' }] : [],
      unavailableWindows: [],
    })),
    overrides: [],
  };
}

export function newEventType(
  scheduleId: string,
  hosts: string[],
  team: boolean
): EventType {
  return {
    id: crypto.randomUUID(),
    title: '',
    slug: '',
    description: '',
    durationMinutes: 30,
    location: '',
    roxCall: true,
    googleMeet: false,
    emailLinkId: null,
    enabled: false,
    scheduleId,
    mode: team ? 'collective' : 'individual',
    hosts,
    ...DEFAULT_BOOKING_RULES,
    requiresConfirmation: false,
    questions: [],
  };
}

export function newDefaultBookingLink(
  scheduleId: string,
  userId: string,
  firstName: string
): EventType {
  const trimmedName = firstName.trim();
  const title = trimmedName
    ? t('scheduling.defaultLinkTitle', { name: trimmedName })
    : t('scheduling.defaultLinkTitleSelf');
  const description = trimmedName
    ? t('scheduling.defaultLinkDescription', { name: trimmedName })
    : t('scheduling.defaultLinkDescriptionSelf');
  return {
    id: crypto.randomUUID(),
    title,
    slug: slugify(title) || 'booking',
    description,
    durationMinutes: 30,
    location: '',
    roxCall: true,
    googleMeet: false,
    emailLinkId: null,
    enabled: true,
    scheduleId,
    mode: 'individual',
    hosts: [userId],
    beforeMinutes: 0,
    afterMinutes: 0,
    noticeMinutes: 120,
    horizonDays: 60,
    intervalMinutes: 30,
    dailyLimit: null,
    requiresConfirmation: false,
    questions: [],
  };
}

/** What guests see as the meeting place before a join link exists. */
type MeetingPlaceSource = {
  roxCall?: boolean;
  googleMeet: boolean;
  location: string;
};

/** Where a booked meeting happens: the host's own location text, or a kind. */
export type MeetingPlace =
  | { kind: 'macro-call' }
  | { kind: 'video' }
  | { kind: 'location'; location: string }
  | { kind: 'unnamed' };

export function meetingPlace(event: MeetingPlaceSource): MeetingPlace {
  if (event.roxCall) return { kind: 'macro-call' };
  if (event.googleMeet) return { kind: 'video' };
  if (event.location) return { kind: 'location', location: event.location };
  return { kind: 'unnamed' };
}

export function meetingPlaceLabel(event: MeetingPlaceSource): string {
  return match(meetingPlace(event))
    .with({ kind: 'macro-call' }, () => t('scheduling.roxCall'))
    .with({ kind: 'video' }, () => t('scheduling.videoMeeting'))
    .with({ kind: 'location' }, (place) => place.location)
    .with({ kind: 'unnamed' }, () => t('scheduling.meetingFallback'))
    .exhaustive();
}

export function slugify(value: string): string {
  return value
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 80);
}

export function validateSchedule(
  schedule: AvailabilitySchedule
): string | undefined {
  if (!schedule.name.trim())
    return t('scheduling.validationScheduleNameRequired');
  try {
    new Intl.DateTimeFormat('en', { timeZone: schedule.timeZone });
  } catch {
    return t('scheduling.validationInvalidTimeZone');
  }
  for (const day of [...schedule.weekly, ...schedule.overrides]) {
    for (const ranges of [day.windows, day.unavailableWindows ?? []]) {
      const windows = [...ranges].sort((a, b) =>
        a.start.localeCompare(b.start)
      );
      for (let i = 0; i < windows.length; i++) {
        const w = windows[i];
        if (
          !/^([01]\d|2[0-3]):[0-5]\d$/.test(w.start) ||
          !/^([01]\d|2[0-3]):[0-5]\d$/.test(w.end) ||
          w.start >= w.end
        )
          return t('scheduling.validationRangeEndAfterStart');
        if (i > 0 && windows[i - 1].end > w.start)
          return t('scheduling.validationRangesCannotOverlap');
      }
    }
    if ((day.unavailableWindows?.length ?? 0) > MAX_UNAVAILABLE_WINDOWS)
      return t('scheduling.validationMaxTimeOffRanges', {
        max: MAX_UNAVAILABLE_WINDOWS,
      });
    if (
      day.windows.some((available) =>
        day.unavailableWindows?.some(
          (unavailable) =>
            available.start < unavailable.end &&
            available.end > unavailable.start
        )
      )
    )
      return t('scheduling.validationHoursAndTimeOffOverlap');
  }
  if (
    new Set(schedule.overrides.map((o) => o.date)).size !==
    schedule.overrides.length
  )
    return t('scheduling.validationOneOverridePerDate');
}

/** Structured validation is the source of truth for both editor and legacy messages. */
export function eventIdentityIssues(
  event: EventType,
  others: EventType[]
): EventValidationIssue[] {
  const issues: EventValidationIssue[] = [];
  if (!event.title.trim())
    issues.push({
      field: 'title',
      message: t('scheduling.validationEventTitleRequired'),
    });
  if (event.slug.trim()) {
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(event.slug))
      issues.push({
        field: 'slug',
        message: t('scheduling.validationSlugPattern'),
      });
    else if (others.some((e) => e.id !== event.id && e.slug === event.slug))
      issues.push({
        field: 'slug',
        message: t('scheduling.validationSlugDuplicate'),
      });
  }
  return issues;
}

export function eventHostIssues(event: EventType): EventValidationIssue[] {
  return event.hosts.length
    ? []
    : [{ field: 'hosts', message: t('scheduling.validationHostRequired') }];
}

export const EVENT_DURATION_MINUTES = { min: 5, max: 480 } as const;

export function eventDurationIssues(event: EventType): EventValidationIssue[] {
  return !Number.isInteger(event.durationMinutes) ||
    event.durationMinutes < EVENT_DURATION_MINUTES.min ||
    event.durationMinutes > EVENT_DURATION_MINUTES.max
    ? [
        {
          field: 'durationMinutes',
          message: t('scheduling.validationDurationBounds'),
        },
      ]
    : [];
}

export function eventRuleIssues(event: EventType): EventValidationIssue[] {
  const issues: EventValidationIssue[] = [];
  if (
    !Number.isInteger(event.intervalMinutes) ||
    event.intervalMinutes < 5 ||
    event.intervalMinutes > 480
  )
    issues.push({
      field: 'intervalMinutes',
      message: t('scheduling.validationIntervalBounds'),
    });
  if (
    event.horizonDays < 1 ||
    event.horizonDays > 365 ||
    !Number.isInteger(event.horizonDays)
  )
    issues.push({
      field: 'horizonDays',
      message: t('scheduling.validationHorizonBounds'),
    });
  for (const field of [
    'beforeMinutes',
    'afterMinutes',
    'noticeMinutes',
  ] as const) {
    const value = event[field];
    if (!Number.isInteger(value) || value < 0 || value > 10080)
      issues.push({
        field,
        message: t('scheduling.validationBufferNoticeBounds'),
      });
  }
  if (
    !issues.some(
      ({ field }) => field === 'horizonDays' || field === 'noticeMinutes'
    ) &&
    event.noticeMinutes >= event.horizonDays * 1440
  )
    issues.push({
      field: 'horizonDays',
      message: t('scheduling.validationHorizonAfterNotice'),
    });
  if (
    event.dailyLimit !== null &&
    (!Number.isInteger(event.dailyLimit) ||
      event.dailyLimit < 1 ||
      event.dailyLimit > 100)
  )
    issues.push({
      field: 'dailyLimit',
      message: t('scheduling.validationDailyLimitBounds'),
    });
  return issues;
}

export function eventQuestionIssues(event: EventType): EventValidationIssue[] {
  return event.questions
    .filter((question) => !question.label.trim())
    .map((question) => ({
      field: 'questions',
      questionId: question.id,
      message: t('scheduling.validationQuestionLabelRequired'),
    }));
}

export function eventValidationIssues(
  event: EventType,
  others: EventType[]
): EventValidationIssue[] {
  return [
    ...eventIdentityIssues(event, others),
    ...eventHostIssues(event),
    ...eventDurationIssues(event),
    ...eventRuleIssues(event),
    ...eventQuestionIssues(event),
  ];
}

export function validateEventIdentity(
  event: EventType,
  others: EventType[]
): string | undefined {
  return eventIdentityIssues(event, others)[0]?.message;
}

export function validateEventHosts(event: EventType): string | undefined {
  return eventHostIssues(event)[0]?.message;
}

export function validateEventDuration(event: EventType): string | undefined {
  return eventDurationIssues(event)[0]?.message;
}

export function validateEventRules(event: EventType): string | undefined {
  return eventRuleIssues(event)[0]?.message;
}

export function validateEventQuestions(event: EventType): string | undefined {
  return eventQuestionIssues(event)[0]?.message;
}

export function validateEvent(
  event: EventType,
  others: EventType[]
): string | undefined {
  return eventValidationIssues(event, others)[0]?.message;
}
