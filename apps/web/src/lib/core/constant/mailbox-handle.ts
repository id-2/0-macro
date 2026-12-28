import { RESERVED_HANDLES } from './reserved-handles.generated';

export { RESERVED_HANDLES };

export const ROX_MAIL_DOMAIN = 'rox.one';

const whiteSpace = /\p{White_Space}/u;

/** Match Rust trim() and to_ascii_lowercase() without rescanning internal runs. */
export function normalizeMailboxHandle(value: string): string {
  let start = 0;
  let end = value.length;
  while (start < end && whiteSpace.test(value.charAt(start))) start++;
  while (end > start && whiteSpace.test(value.charAt(end - 1))) end--;
  return value
    .slice(start, end)
    .replace(/[A-Z]/g, (char) => char.toLowerCase());
}

/** New claims only. Never use this to decide whether to deliver existing mail. */
export function isAllowedHandle(value: string): boolean {
  const handle = normalizeMailboxHandle(value);
  return (
    /^[a-z0-9._-]{3,32}$/.test(handle) &&
    !handle.startsWith('.') &&
    !handle.endsWith('.') &&
    !handle.includes('..') &&
    RESERVED_HANDLES[handle] !== true
  );
}

export function mailboxAddress(handle: string): string {
  return `${normalizeMailboxHandle(handle)}@${ROX_MAIL_DOMAIN}`;
}

export function profileUrl(handle: string): string {
  return `https://${ROX_MAIL_DOMAIN}/@${encodeURIComponent(normalizeMailboxHandle(handle))}`;
}
