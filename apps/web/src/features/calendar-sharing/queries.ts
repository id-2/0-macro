import {
  type CalendarEvent,
  type CalendarSource,
  DEFAULT_GUEST_POLICY,
  NO_VIEWER_CAPABILITIES,
} from '@app/features/calendar/types';
import { t } from '@app/lib/i18n';
import { useUserId } from '@core/context/user';
import { throwOnErr } from '@core/util/result';
import type { CalendarOccurrenceQueryRange } from '@queries/calendar/occurrences';
import {
  type CalendarShare,
  type CalendarShareRole,
  type CreateSharedCalendarEventInput,
  calendarSharingClient,
  type SharedCalendarOccurrence,
  type UpdateSharedCalendarEventInput,
} from '@service-email/calendar-sharing';
import {
  queryOptions,
  useMutation,
  useQueries,
  useQuery,
  useQueryClient,
} from '@tanstack/solid-query';
import { type Accessor, createMemo } from 'solid-js';

const SHARED_CALENDAR_SOURCE_PREFIX = 'shared-calendar:';
const FALLBACK_SHARED_COLOR = '#6366f1';

export function sharedCalendarSourceId(shareId: string): string {
  return `${SHARED_CALENDAR_SOURCE_PREFIX}${shareId}`;
}

export function sharedCalendarShareIdFromSource(
  sourceId: string
): string | undefined {
  return sourceId.startsWith(SHARED_CALENDAR_SOURCE_PREFIX)
    ? sourceId.slice(SHARED_CALENDAR_SOURCE_PREFIX.length)
    : undefined;
}

export const calendarSharingKeys = {
  all: ['calendar-sharing'] as const,
  settings: (calendarId: string) =>
    ['calendar-sharing', 'settings', calendarId] as const,
  incoming: (userId?: string) =>
    ['calendar-sharing', 'incoming', userId ?? 'anon'] as const,
  occurrences: (shareId: string, start: string, end: string) =>
    ['calendar-sharing', 'occurrences', shareId, start, end] as const,
  publicFeed: (token: string, start: string, end: string) =>
    ['calendar-sharing', 'public-feed', token, start, end] as const,
};

export function mapSharedOccurrenceToCalendarEvent(
  share: CalendarShare,
  occ: SharedCalendarOccurrence
): CalendarEvent {
  const sourceId = sharedCalendarSourceId(share.id);
  const color = share.calendarColor || FALLBACK_SHARED_COLOR;
  const source: CalendarSource = {
    id: sourceId,
    name: share.calendarName,
    color,
    emailAddress: share.ownerEmail ?? undefined,
  };
  const allDay = !occ.startsAt && Boolean(occ.startDate);
  const start = occ.startsAt ?? occ.startDate ?? '';
  const end = occ.endsAt ?? occ.endDate ?? start;
  const title = occ.isBusyOnly
    ? t('calendar.shareBusyBlock')
    : occ.title?.trim() || t('calendar.agendaUntitled');

  return {
    id: `shared:${share.id}:${occ.eventId}:${occ.occurrenceKey}`,
    eventId: occ.eventId,
    occurrenceKey: occ.occurrenceKey,
    isCancelled: false,
    isReadOnly: !occ.canEdit,
    attendees: [],
    guestPolicy: DEFAULT_GUEST_POLICY,
    viewerCan: NO_VIEWER_CAPABILITIES,
    calendarId: share.calendarId,
    sourceCalendarIds: [sourceId],
    recurrenceLines: [],
    timeZone: share.calendarTimeZone ?? undefined,
    title,
    start,
    end,
    allDay,
    calendar: source,
    visibleCalendars: [source],
    location: occ.location ?? undefined,
    description: occ.description ?? undefined,
    sharedCalendar: {
      shareId: share.id,
      role: share.role,
      ownerEmail: share.ownerEmail ?? undefined,
      canEdit: occ.canEdit,
      isBusyOnly: occ.isBusyOnly,
    },
  };
}

function shareSettingsOptions(calendarId: string) {
  return queryOptions({
    queryKey: calendarSharingKeys.settings(calendarId),
    enabled: Boolean(calendarId),
    staleTime: 15_000,
    queryFn: () =>
      throwOnErr(() => calendarSharingClient.getSettings(calendarId)),
  });
}

export function useCalendarShareSettingsQuery(
  calendarId: Accessor<string | undefined>
) {
  return useQuery(() => shareSettingsOptions(calendarId() ?? ''));
}

function incomingSharesOptions(userId: string | undefined) {
  return queryOptions({
    queryKey: calendarSharingKeys.incoming(userId),
    enabled: Boolean(userId),
    staleTime: 15_000,
    queryFn: async () =>
      (await throwOnErr(() => calendarSharingClient.listIncomingShares()))
        .shares,
  });
}

export function useIncomingCalendarSharesQuery() {
  const userId = useUserId();
  return useQuery(() => incomingSharesOptions(userId()));
}

function sharedOccurrencesOptions(
  share: CalendarShare,
  { start, end }: CalendarOccurrenceQueryRange,
  refetchOnWindowFocus: boolean
) {
  return queryOptions({
    queryKey: calendarSharingKeys.occurrences(share.id, start, end),
    staleTime: 15_000,
    refetchOnWindowFocus,
    queryFn: async () => {
      const result = await throwOnErr(() =>
        calendarSharingClient.listSharedOccurrences(share.id, start, end)
      );
      return result.occurrences.map((occ) =>
        mapSharedOccurrenceToCalendarEvent(share, occ)
      );
    },
  });
}

export function useSharedCalendarEvents(options: {
  range: Accessor<CalendarOccurrenceQueryRange>;
  isSourceVisible: (sourceId: string) => boolean;
  refetchOnWindowFocus?: Accessor<boolean>;
}) {
  const incomingQuery = useIncomingCalendarSharesQuery();
  const visibleAcceptedShares = createMemo(() =>
    (incomingQuery.data ?? []).filter(
      (share) =>
        share.status === 'accepted' &&
        options.isSourceVisible(sharedCalendarSourceId(share.id))
    )
  );

  const occurrenceQueries = useQueries(() => {
    const current = options.range();
    const shares = visibleAcceptedShares();
    const refetchFocus = options.refetchOnWindowFocus?.() ?? false;
    return {
      queries: shares.map((share) =>
        sharedOccurrencesOptions(share, current, refetchFocus)
      ),
    };
  });

  const events = createMemo<CalendarEvent[]>(() => {
    const merged: CalendarEvent[] = [];
    for (const query of occurrenceQueries) {
      if (query.data) merged.push(...query.data);
    }
    return merged;
  });

  return {
    incomingQuery,
    visibleAcceptedShares,
    events,
  };
}

function publicFeedOptions(token: string, start: string, end: string) {
  return queryOptions({
    queryKey: calendarSharingKeys.publicFeed(token, start, end),
    enabled: Boolean(token && start && end),
    retry: false,
    staleTime: 30_000,
    queryFn: () =>
      throwOnErr(() =>
        calendarSharingClient.getPublicCalendarFeed(token, start, end)
      ),
  });
}

export function usePublicCalendarFeedQuery(
  token: Accessor<string>,
  start: Accessor<string>,
  end: Accessor<string>
) {
  return useQuery(() => publicFeedOptions(token(), start(), end()));
}

export function useCreateCalendarShareMutation(
  calendarId: Accessor<string | undefined>
) {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (vars: { recipientEmail: string; role: CalendarShareRole }) => {
      const id = calendarId();
      if (!id) throw new Error('Calendar is not selected');
      return throwOnErr(() => calendarSharingClient.createShare(id, vars));
    },
    onSuccess: () => {
      const id = calendarId();
      if (id) {
        void queryClient.invalidateQueries({
          queryKey: calendarSharingKeys.settings(id),
        });
      }
    },
  }));
}

export function useUpdateCalendarShareRoleMutation(
  calendarId: Accessor<string | undefined>
) {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (vars: { shareId: string; role: CalendarShareRole }) =>
      throwOnErr(() =>
        calendarSharingClient.updateShareRole(vars.shareId, vars.role)
      ),
    onSuccess: () => {
      const id = calendarId();
      if (id) {
        void queryClient.invalidateQueries({
          queryKey: calendarSharingKeys.settings(id),
        });
      }
    },
  }));
}

export function useRevokeCalendarShareMutation(
  calendarId?: Accessor<string | undefined>
) {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (shareId: string) =>
      throwOnErr(() => calendarSharingClient.revokeShare(shareId)),
    onSuccess: () => {
      const id = calendarId?.();
      if (id) {
        void queryClient.invalidateQueries({
          queryKey: calendarSharingKeys.settings(id),
        });
      }
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'incoming'],
      });
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'occurrences'],
      });
    },
  }));
}

export function useAcceptCalendarShareMutation() {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (shareId: string) =>
      throwOnErr(() => calendarSharingClient.acceptShare(shareId)),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'incoming'],
      });
    },
  }));
}

export function useAcceptCalendarShareByTokenMutation() {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (token: string) =>
      throwOnErr(() => calendarSharingClient.acceptShareByToken(token)),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'incoming'],
      });
    },
  }));
}

export function useUpsertPublicCalendarLinkMutation(
  calendarId: Accessor<string | undefined>
) {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (vars: {
      enabled: boolean;
      showEventTitles: boolean;
      regenerateToken?: boolean;
    }) => {
      const id = calendarId();
      if (!id) throw new Error('Calendar is not selected');
      return throwOnErr(() => calendarSharingClient.upsertPublicLink(id, vars));
    },
    onSuccess: () => {
      const id = calendarId();
      if (id) {
        void queryClient.invalidateQueries({
          queryKey: calendarSharingKeys.settings(id),
        });
      }
    },
  }));
}

export function useRevokePublicCalendarLinkMutation(
  calendarId: Accessor<string | undefined>
) {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: () => {
      const id = calendarId();
      if (!id) throw new Error('Calendar is not selected');
      return throwOnErr(() => calendarSharingClient.revokePublicLink(id));
    },
    onSuccess: () => {
      const id = calendarId();
      if (id) {
        void queryClient.invalidateQueries({
          queryKey: calendarSharingKeys.settings(id),
        });
      }
    },
  }));
}

export function useCreateSharedCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (vars: {
      shareId: string;
      input: CreateSharedCalendarEventInput;
    }) =>
      throwOnErr(() =>
        calendarSharingClient.createSharedEvent(vars.shareId, vars.input)
      ),
    onSuccess: (_data, vars) => {
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'occurrences', vars.shareId],
      });
    },
  }));
}

export function useUpdateSharedCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (vars: {
      shareId: string;
      eventId: string;
      input: UpdateSharedCalendarEventInput;
    }) =>
      throwOnErr(() =>
        calendarSharingClient.updateSharedEvent(
          vars.shareId,
          vars.eventId,
          vars.input
        )
      ),
    onSuccess: (_data, vars) => {
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'occurrences', vars.shareId],
      });
    },
  }));
}

export function useDeleteSharedCalendarEventMutation() {
  const queryClient = useQueryClient();
  return useMutation(() => ({
    mutationFn: (vars: { shareId: string; eventId: string }) =>
      throwOnErr(() =>
        calendarSharingClient.deleteSharedEvent(vars.shareId, vars.eventId)
      ),
    onSuccess: (_data, vars) => {
      void queryClient.invalidateQueries({
        queryKey: ['calendar-sharing', 'occurrences', vars.shareId],
      });
    },
  }));
}
