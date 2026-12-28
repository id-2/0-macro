import { formatLocale } from '@app/lib/i18n';

type DateValue = Date | string | number;

export function formatFullDate(date: DateValue): string {
  return new Date(date)
    .toLocaleString(formatLocale(), {
      weekday: 'long',
      year: 'numeric',
      month: 'long',
      day: 'numeric',
      hour: 'numeric',
      minute: '2-digit',
      timeZoneName: 'short',
    })
    .replace(',', '');
}

export function formatShortDateTime(date: DateValue): string {
  const time = new Date(date).toLocaleTimeString(formatLocale(), {
    hour: 'numeric',
    minute: '2-digit',
  });
  return `${formatShortDate(date)}, ${time}`;
}

export function formatShortDate(date: DateValue): string {
  const d = new Date(date);
  if (d.getFullYear() !== new Date().getFullYear()) {
    return d.toLocaleDateString(formatLocale(), {
      month: 'numeric',
      day: 'numeric',
      year: '2-digit',
    });
  }
  return d.toLocaleDateString(formatLocale(), {
    month: 'short',
    day: 'numeric',
  });
}
