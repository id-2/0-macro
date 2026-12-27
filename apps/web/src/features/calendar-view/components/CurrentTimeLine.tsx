import { cn } from '@ui';
import { createMemo, createSignal, onCleanup, onMount } from 'solid-js';

export const CURRENT_TIME_UPDATE_INTERVAL_MS = 60_000;

export function formatCurrentTime(date: Date): string {
  const hours = String(date.getHours()).padStart(2, '0');
  const minutes = String(date.getMinutes()).padStart(2, '0');
  return `${hours}:${minutes}`;
}

export function getCurrentTimePercent(date: Date): number {
  const totalMinutes = date.getHours() * 60 + date.getMinutes();
  return (totalMinutes / (24 * 60)) * 100;
}

export interface CurrentTimeLineProps {
  /** Optional initial time (defaults to current system time). */
  initialTime?: Date;
  /** Optional extra class names for the positioned wrapper. */
  class?: string;
}

/**
 * Live horizontal red indicator line with an `HH:MM` pill badge.
 * Updates every 60 seconds and clears its interval on cleanup.
 */
export function CurrentTimeLine(props: CurrentTimeLineProps) {
  const [now, setNow] = createSignal<Date>(props.initialTime ?? new Date());

  onMount(() => {
    const intervalId = window.setInterval(() => {
      setNow(new Date());
    }, CURRENT_TIME_UPDATE_INTERVAL_MS);

    onCleanup(() => {
      window.clearInterval(intervalId);
    });
  });

  const timeLabel = createMemo(() => formatCurrentTime(now()));
  const topPercent = createMemo(() => getCurrentTimePercent(now()));

  return (
    <div
      data-testid="current-time-line"
      aria-hidden="true"
      class={cn(
        'pointer-events-none absolute inset-x-0 z-20 flex -translate-y-1/2 items-center',
        props.class
      )}
      style={{ top: `${topPercent()}%` }}
    >
      <span
        data-testid="current-time-pill"
        class="ml-1 shrink-0 rounded-full bg-red-500 px-1.5 py-0.5 text-[10px] font-semibold leading-none text-white tabular-nums shadow-xs"
      >
        {timeLabel()}
      </span>
      <span class="h-[2px] min-w-0 flex-1 bg-red-500" />
    </div>
  );
}
