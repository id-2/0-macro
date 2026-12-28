import { formatLocale } from '@app/lib/i18n';

/** A call's length in the interface language's shortest units: `1h 5m`, `10 мин 0 с`. */
export function formatCallDuration(ms: number): string {
  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const amount = (value: number, unit: 'hour' | 'minute' | 'second') =>
    new Intl.NumberFormat(formatLocale(), {
      style: 'unit',
      unit,
      unitDisplay: 'narrow',
    }).format(value);
  if (hours > 0) return `${amount(hours, 'hour')} ${amount(minutes, 'minute')}`;
  if (minutes > 0)
    return `${amount(minutes, 'minute')} ${amount(seconds, 'second')}`;
  return amount(seconds, 'second');
}
