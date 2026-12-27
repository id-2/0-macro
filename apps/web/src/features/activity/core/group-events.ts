import { dateBucket } from '@app/features/soup/collection/date-buckets';
import { type TranslationKey, t } from '@app/lib/i18n';
import { collapseRuns, type FeedEntry } from './collapse-runs';
import type { ActivityEvent } from './event';

export type FeedGroup = {
  key: string;
  label: string;
  entries: FeedEntry[];
};

/** The shared buckets carry English labels, so the heading goes by key. */
const DAY_HEADINGS: Record<string, TranslationKey> = {
  today: 'activity.day_today',
  yesterday: 'activity.day_yesterday',
  'last-7-days': 'activity.day_last7Days',
  'earlier-this-month': 'activity.day_earlierThisMonth',
  'last-month': 'activity.day_lastMonth',
  older: 'activity.day_older',
};

function dayHeading(bucket: { key: string; label: string }): string {
  const key = DAY_HEADINGS[bucket.key];
  return key ? t(key) : bucket.label;
}

/**
 * Bucket newest-first events by day, then fold each day's consecutive
 * same-entity events into runs. Bucketing first keeps a run inside one day
 * header.
 */
export function groupEventsByDay(events: ActivityEvent[]): FeedGroup[] {
  const buckets: Array<{
    key: string;
    label: string;
    events: ActivityEvent[];
  }> = [];
  for (const event of events) {
    const bucket = dateBucket(event.occurredAt);
    const last = buckets[buckets.length - 1];
    if (last?.key === bucket.key) {
      last.events.push(event);
    } else {
      buckets.push({
        key: bucket.key,
        label: dayHeading(bucket),
        events: [event],
      });
    }
  }
  return buckets.map(({ key, label, events }) => ({
    key,
    label,
    entries: collapseRuns(events),
  }));
}
