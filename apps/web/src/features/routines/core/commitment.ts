import { z } from 'zod';

const fields = z.enum(['promise', 'quote', 'deadline', 'draft']);
const template = z.strictObject({
  kind: z.literal('rox.commitment'),
  version: z.literal(1),
  fields: z
    .array(fields)
    .length(4)
    .refine((order) => new Set(order).size === 4),
  leadMinutes: z.literal([15, 60, 1440]),
});

export type CommitmentLayout = z.infer<typeof template>;
export type CommitmentField = CommitmentLayout['fields'][number];

export function initialCommitmentLayout(): CommitmentLayout {
  return {
    kind: 'rox.commitment',
    version: 1,
    fields: ['promise', 'quote', 'deadline', 'draft'],
    leadMinutes: 60,
  };
}

/** Only the field permutation and lead time can move between workspaces. */
export function importCommitmentLayout(
  raw: string
): CommitmentLayout | undefined {
  if (raw.length > 1024) return;
  try {
    const value: unknown = JSON.parse(raw);
    return template.safeParse(value).data;
  } catch {
    return;
  }
}

export function moveCommitmentField(
  layout: CommitmentLayout,
  field: CommitmentField,
  delta: -1 | 1
): CommitmentLayout {
  const order = layout.fields.slice();
  const index = order.indexOf(field);
  const other = index + delta;
  if (index < 0 || other < 0 || other >= order.length) return layout;
  order[index] = order[other];
  order[other] = field;
  return { ...layout, fields: order };
}

/** A fixed offset makes even a repeated local time unambiguous. */
export function commitmentDeadline(wall: string, offset: string) {
  if (!/^[1-9]\d{3}-\d\d-\d\dT\d\d:\d\d$/.test(wall)) return;
  if (!/^[+-](?:(?:0\d|1[0-3]):[0-5]\d|14:00)$/.test(offset)) return;
  const utc = new Date(wall + ':00Z');
  // Date normalizes a nonexistent day to the following month.
  if (
    !Number.isFinite(utc.valueOf()) ||
    utc.toISOString().slice(0, 16) !== wall
  )
    return;
  const parsed = new Date(wall + offset);
  if (Number.isFinite(parsed.valueOf()) && parsed.getUTCFullYear() <= 9999)
    return parsed;
}

export function localOffset(date: Date) {
  const minutes = -date.getTimezoneOffset();
  const absolute = Math.abs(minutes);
  const hours = String(Math.floor(absolute / 60)).padStart(2, '0');
  const rest = String(absolute % 60).padStart(2, '0');
  return (minutes < 0 ? '-' : '+') + hours + ':' + rest;
}

export type CommitmentContent = {
  message: string;
  quote: string;
  promise: string;
  wall: string;
  offset: string;
  draft: string;
};

export function verifyCommitment(entry: CommitmentContent) {
  const quote = entry.quote.trim();
  if (!quote || !entry.message.includes(quote)) return;
  if (!entry.promise.trim() || !entry.draft.trim()) return;
  const deadline = commitmentDeadline(entry.wall, entry.offset);
  if (!deadline) return;
  return {
    quote,
    promise: entry.promise.trim(),
    deadline,
    draft: entry.draft.trim(),
  };
}

function timestamp(date: Date) {
  return date.toISOString().slice(0, 19).replace(/[-:]/g, '') + 'Z';
}

// Calendar text must not be able to inject properties, alarms or recipients.
// Fold on character boundaries because the line limit counts UTF-8 octets.
function summary(title: string) {
  const escaped = title
    .replace(/\\/g, '\\\\')
    .replace(/[\r\n]+/g, '\\n')
    .replace(/[,;]/g, '\\$&');
  const encoder = new TextEncoder();
  let line = 'SUMMARY:';
  let size = line.length;
  for (const char of escaped) {
    const count = encoder.encode(char).length;
    if (size + count > 75) {
      line += '\r\n ';
      size = 1;
    }
    line += char;
    size += count;
  }
  return line;
}

/** A private local reminder, never a meeting invitation. */
export function commitmentCalendar(
  entry: NonNullable<ReturnType<typeof verifyCommitment>>,
  lead: CommitmentLayout['leadMinutes'],
  id: string,
  created: Date
) {
  return [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//Rox//Commitments//EN',
    'BEGIN:VEVENT',
    'UID:' + id,
    'DTSTAMP:' + timestamp(created),
    'DTSTART:' + timestamp(entry.deadline),
    'CLASS:PRIVATE',
    summary(entry.promise),
    'BEGIN:VALARM',
    'ACTION:DISPLAY',
    'DESCRIPTION:Reminder',
    'TRIGGER:-PT' + lead + 'M',
    'END:VALARM',
    'END:VEVENT',
    'END:VCALENDAR',
    '',
  ].join('\r\n');
}
