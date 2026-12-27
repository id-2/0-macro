import { t } from '@app/lib/i18n';
import ClockIcon from '@icon/system/regular/clock.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import VideoCameraIcon from '@icon/system/regular/video-camera.svg';
import { Button, Skeleton } from '@ui';
import { cn } from '@ui/utils/classname';
import { Match, Show, Switch } from 'solid-js';

/** Only facts the calendar event carries; nothing here is assumed. */
export type UpcomingMeeting = {
  id: string;
  title: string;
  when: string;
  startsInMinutes?: number;
  /** People invited, when the event lists any. */
  attendeeCount?: number;
  /** Whether the event has a call link to open. */
  joinable: boolean;
};

const MINUTES_PER_DAY = 24 * 60;

/** How soon a meeting starts, e.g. "In 1 h 35 min". */
export function formatCountdownLabel(startsInMinutes?: number): string {
  const total = Math.round(startsInMinutes ?? 0);
  if (total <= 0) return t('callsView.now');
  if (total < 60) return t('callsView.inMinutes', { minutes: total });
  if (total >= MINUTES_PER_DAY) {
    return t('callsView.inDays', {
      count: Math.round(total / MINUTES_PER_DAY),
    });
  }
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  return minutes > 0
    ? t('callsView.inHoursMinutes', { hours, minutes })
    : t('callsView.inHours', { hours });
}

/** The next calendar meeting, with a way into its call or the calendar. */
export function UpcomingMeetingCard(props: {
  meeting: UpcomingMeeting | null;
  loading?: boolean;
  failed?: boolean;
  onJoin: (meeting: UpcomingMeeting) => void;
  onOpenCalendar: () => void;
}) {
  return (
    <section
      aria-label={t('callsView.nextMeeting')}
      class="flex h-full min-h-42 flex-col justify-between gap-4 rounded-xl border border-edge-muted bg-panel p-4"
    >
      <Switch>
        <Match when={props.meeting}>
          {(meeting) => (
            <>
              <div class="flex min-w-0 flex-col gap-3">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <span class="text-xs font-medium text-ink-muted">
                    {t('callsView.nextMeeting')}
                  </span>
                  <span
                    data-upcoming-meeting-countdown=""
                    class={cn(
                      'rounded-full px-2.5 py-1 text-xs font-semibold',
                      (meeting().startsInMinutes ?? 0) <= 5
                        ? 'bg-success-bg text-success-ink'
                        : 'bg-ink/8 text-ink'
                    )}
                  >
                    {formatCountdownLabel(meeting().startsInMinutes)}
                  </span>
                </div>
                <h2 class="line-clamp-2 text-base font-semibold text-ink wrap-break-word">
                  {meeting().title}
                </h2>
                <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-sm text-ink-muted">
                  <span class="inline-flex items-center gap-1.5">
                    <ClockIcon class="size-4 shrink-0" />
                    {meeting().when}
                  </span>
                  <Show when={meeting().attendeeCount}>
                    {(count) => (
                      <span class="inline-flex items-center gap-1.5">
                        <UsersIcon class="size-4 shrink-0" />
                        {t('callsView.attendees', { count: count() })}
                      </span>
                    )}
                  </Show>
                </div>
              </div>
              <div class="flex flex-wrap items-center justify-end gap-2">
                <Show when={!meeting().joinable}>
                  <span class="mr-auto text-xs text-ink-muted">
                    {t('callsView.noLink')}
                  </span>
                </Show>
                <Button
                  variant="secondary"
                  size="md"
                  onClick={() => props.onOpenCalendar()}
                >
                  {t('callsView.openCalendar')}
                </Button>
                <Show when={meeting().joinable}>
                  <Button
                    variant="primary"
                    size="md"
                    aria-label={t('callsView.joinNamed', {
                      title: meeting().title,
                    })}
                    onClick={() => props.onJoin(meeting())}
                  >
                    <VideoCameraIcon class="size-4" />
                    {t('callsView.join')}
                  </Button>
                </Show>
              </div>
            </>
          )}
        </Match>
        <Match when={props.loading}>
          <Skeleton.List label={t('callsView.loadingMeetings')} count={3} />
        </Match>
        <Match when={true}>
          <div class="flex flex-col gap-1.5">
            <p class="text-sm font-semibold text-ink">
              {props.failed
                ? t('callsView.meetingsFailed')
                : t('callsView.noMeetings')}
            </p>
            <Show when={!props.failed}>
              <p class="text-sm text-ink-muted">
                {t('callsView.noMeetingsDescription')}
              </p>
            </Show>
          </div>
          <div class="flex justify-end">
            <Button
              variant="secondary"
              size="md"
              onClick={() => props.onOpenCalendar()}
            >
              {t('callsView.openCalendar')}
            </Button>
          </div>
        </Match>
      </Switch>
    </section>
  );
}
