import ClockIcon from '@icon/system/regular/clock.svg';
import SparkleIcon from '@icon/system/regular/sparkle.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import VideoCameraIcon from '@icon/system/regular/video-camera.svg';
import { cn } from '@ui/utils/classname';
import { Show } from 'solid-js';

export type UpcomingMeeting = {
  id: string;
  title: string;
  timeRange: string;
  startsInMinutes?: number;
  countdownLabel?: string;
  attendeeCount: number;
  attendeePreview?: string;
  aiNotesEnabled: boolean;
  channelName?: string;
};

export type UpcomingMeetingCardProps = {
  meeting?: UpcomingMeeting | null;
  onJoin?: (meeting: UpcomingMeeting) => void;
  onViewDetails?: (meeting: UpcomingMeeting) => void;
  showEmptyState?: boolean;
  class?: string;
};

/**
 * Formats a concise Russian countdown label for an upcoming meeting.
 */
export function formatCountdownLabel(startsInMinutes?: number): string {
  if (startsInMinutes === undefined || startsInMinutes <= 0) {
    return 'Сейчас';
  }
  if (startsInMinutes < 60) {
    return `Через ${Math.round(startsInMinutes)} мин`;
  }
  const hours = Math.floor(startsInMinutes / 60);
  const mins = Math.round(startsInMinutes % 60);
  return mins > 0 ? `Через ${hours} ч ${mins} мин` : `Через ${hours} ч`;
}

function formatAttendeesLabel(count: number): string {
  const abs = Math.abs(count) % 100;
  const last = abs % 10;
  if (abs > 10 && abs < 20) return `${count} участников`;
  if (last > 1 && last < 5) return `${count} участника`;
  if (last === 1) return `${count} участник`;
  return `${count} участников`;
}

/**
 * Featured upcoming meeting card with countdown badge, metadata, AI notes status,
 * and a primary Join action button. Stacks cleanly on mobile viewports.
 */
export function UpcomingMeetingCard(props: UpcomingMeetingCardProps) {
  const countdown = () => {
    const m = props.meeting;
    if (!m) return '';
    return m.countdownLabel ?? formatCountdownLabel(m.startsInMinutes);
  };

  return (
    <Show
      when={props.meeting}
      fallback={
        <Show when={props.showEmptyState !== false}>
          <section
            aria-label="Ближайшая встреча"
            data-upcoming-meeting-empty=""
            class={cn(
              'flex h-full min-h-[168px] flex-col items-start justify-center gap-2 rounded-2xl border border-dashed border-edge-muted bg-panel/60 p-5',
              props.class
            )}
          >
            <span class="inline-flex size-9 items-center justify-center rounded-xl bg-ink/8 text-ink-muted">
              <VideoCameraIcon class="size-4.5" />
            </span>
            <p class="text-sm font-semibold text-ink">
              Ближайших встреч пока нет
            </p>
            <p class="text-xs text-ink-muted">
              Создайте новую встречу или запланируйте звонок в календаре.
            </p>
          </section>
        </Show>
      }
    >
      {(meeting) => (
        <section
          aria-label="Ближайшая встреча"
          data-upcoming-meeting-card={meeting().id}
          class={cn(
            'flex h-full min-h-[168px] flex-col justify-between gap-4 rounded-2xl border border-edge-muted bg-panel p-4 shadow-xs sm:p-5',
            props.class
          )}
        >
          <div class="flex flex-col gap-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <span
                data-upcoming-meeting-countdown=""
                class={cn(
                  'inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-semibold',
                  (meeting().startsInMinutes ?? 0) <= 5
                    ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                    : 'bg-accent/12 text-accent'
                )}
              >
                <span class="size-1.5 rounded-full bg-current" />
                {countdown()}
              </span>

              <span
                data-upcoming-meeting-ai-status={
                  meeting().aiNotesEnabled ? 'enabled' : 'disabled'
                }
                class={cn(
                  'inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium',
                  meeting().aiNotesEnabled
                    ? 'bg-violet-500/12 text-violet-700 dark:text-violet-300'
                    : 'bg-ink/8 text-ink-muted'
                )}
              >
                <SparkleIcon class="size-3.5" />
                {meeting().aiNotesEnabled
                  ? 'AI-конспект включён'
                  : 'AI-конспект выключен'}
              </span>
            </div>

            <div class="min-w-0">
              <h2 class="truncate text-lg font-semibold leading-snug text-ink sm:text-xl">
                {meeting().title}
              </h2>
              <Show when={meeting().channelName}>
                {(channel) => (
                  <p class="mt-0.5 truncate text-xs text-ink-muted">
                    {channel()}
                  </p>
                )}
              </Show>
            </div>

            <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs text-ink-muted sm:text-sm">
              <span class="inline-flex items-center gap-1.5">
                <ClockIcon class="size-4 shrink-0" />
                <span>{meeting().timeRange}</span>
              </span>
              <span class="inline-flex items-center gap-1.5">
                <UsersIcon class="size-4 shrink-0" />
                <span>
                  {formatAttendeesLabel(meeting().attendeeCount)}
                  <Show when={meeting().attendeePreview}>
                    {(preview) => ` · ${preview()}`}
                  </Show>
                </span>
              </span>
            </div>
          </div>

          <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <Show when={props.onViewDetails}>
              <button
                type="button"
                onClick={() => props.onViewDetails?.(meeting())}
                class="inline-flex h-9 items-center justify-center rounded-xl border border-edge-muted bg-transparent px-3.5 text-sm font-medium text-ink transition-colors hover:bg-ink/6 focus-visible:outline-2 focus-visible:outline-accent"
              >
                Подробнее
              </button>
            </Show>
            <button
              type="button"
              data-upcoming-meeting-join=""
              onClick={() => props.onJoin?.(meeting())}
              class="inline-flex h-10 w-full items-center justify-center gap-2 rounded-xl bg-accent px-5 text-sm font-semibold text-white transition-opacity hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent sm:ml-auto sm:w-auto"
            >
              <VideoCameraIcon class="size-4" />
              Войти
            </button>
          </div>
        </section>
      )}
    </Show>
  );
}
