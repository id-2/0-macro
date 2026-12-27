import { formatLocale, t } from '@app/lib/i18n';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import { createMemo, createSignal, For, Show } from 'solid-js';
import type { ContributionDay } from '../core/contribution-grid';
import { dayLabel } from '../core/day-label';

/** The picked day's count in words, so the board needs no hover. */
export function DayReadout(props: { id: string; day?: ContributionDay }) {
  return (
    <p
      id={props.id}
      class="px-4 py-2 text-ink-muted"
      aria-live="polite"
      data-activity-readout
    >
      <Show when={props.day}>
        {(day) => (
          <>
            {dayLabel(day().date)}:{' '}
            <span class="text-ink">
              {t('activity.countActions', { count: day().count })}
            </span>
          </>
        )}
      </Show>
    </p>
  );
}

/**
 * The board as text: what one action is, and every day that has any, newest
 * first. Closed until asked for; its rows are built only when opened.
 */
export function ActionDaysList(props: { days: ContributionDay[] }) {
  const [open, setOpen] = createSignal(false);
  const active = createMemo(() =>
    open() ? props.days.filter((day) => day.count > 0).reverse() : []
  );
  return (
    <details
      class="group/days px-4 py-2"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary class="flex list-none items-center gap-1.5 rounded-sm text-ink-muted hover:text-ink focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/40 touch:min-h-11 [&::-webkit-details-marker]:hidden">
        <CaretDownIcon
          aria-hidden="true"
          class="-rotate-90 size-3 shrink-0 group-open/days:rotate-0"
        />
        {t('activity.daysTable')}
      </summary>
      <div class="mt-2 flex flex-col gap-2">
        <p class="max-w-[80ch] text-ink-muted">
          <span class="text-ink">{t('activity.metricNoteTitle')}.</span>{' '}
          {t('activity.metricNote')}
        </p>
        <Show
          when={active().length > 0}
          fallback={
            <p class="text-ink-muted">{t('activity.daysTableEmpty')}</p>
          }
        >
          <div class="max-h-64 overflow-y-auto">
            <table class="w-full max-w-md text-left tabular-nums">
              <thead class="sticky top-0 bg-surface text-ink-extra-muted">
                <tr>
                  <th scope="col" class="py-1 font-normal">
                    {t('activity.columnDay')}
                  </th>
                  <th scope="col" class="py-1 text-right font-normal">
                    {t('activity.columnActions')}
                  </th>
                </tr>
              </thead>
              <tbody class="divide-y divide-edge-muted">
                <For each={active()}>
                  {(day) => (
                    <tr>
                      <td class="py-1 text-ink-muted">{dayLabel(day.date)}</td>
                      <td class="py-1 text-right text-ink">
                        {day.count.toLocaleString(formatLocale())}
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </div>
        </Show>
      </div>
    </details>
  );
}
