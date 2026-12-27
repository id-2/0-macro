import { shortTimeZoneLabel } from '@app/components/timezone-select/timezone-options';
import { createDeviceTimeZone } from '@app/features/calendar-time-zone/calendar-time-zone';
import { t } from '@app/lib/i18n';
import { Tooltip } from '@ui';
import { Show } from 'solid-js';

/**
 * The zone the grid's hours are in. The grid draws in the device's zone,
 * whatever zone the person set for new events.
 */
export function CalendarGridTimeZone() {
  const zone = createDeviceTimeZone();
  return (
    <Show when={zone()}>
      {(zone) => (
        <Tooltip
          label={t('calendarExtra.gridTimeZone', {
            zone: zone().replaceAll('_', ' '),
          })}
        >
          <span
            class="shrink-0 text-xs text-ink-muted tabular-nums"
            data-calendar-grid-time-zone
          >
            {shortTimeZoneLabel(zone())}
          </span>
        </Tooltip>
      )}
    </Show>
  );
}
