/**
 * Keeps email addresses out of PostHog. A Rox user id is `macro|<email>`, so
 * both ids and bare addresses are replaced with the SHA-256 of the user id.
 * Server events (`analytics_client`'s `person_id.rs`) and traces
 * (`rox_entrypoint`'s `hashed_emails.rs`) use the same value, so one person
 * keeps one id across all three.
 */
import { sha256 } from '@noble/hashes/sha2';
import { bytesToHex } from '@noble/hashes/utils';

const LOCAL = '(?:%2B|[^\\s|<>"\'`,;:()\\[\\]{}=/\\\\@&?#%])+';
const LABEL = '[\\p{L}\\p{N}_-]+';

// The second form needs a letters-first last label, so `pkg@1.2.3` is not an
// address.
const EMAIL = new RegExp(
  `(?<prefix>macro|rox)(?:\\||%7C)(?<idLocal>${LOCAL})(?:@|%40)(?<idDomain>${LABEL}(?:\\.${LABEL})*)` +
    `|(?<local>${LOCAL})(?:@|%40)(?<domain>(?:${LABEL}\\.)+\\p{L}[\\p{L}\\p{N}-]+)`,
  'giu'
);

/** Replaces every user id and email address in `text` with the person id. */
export function hashEmails(text: string): string {
  if (!text.includes('@') && !text.includes('%40')) return text;
  return text.replace(EMAIL, (...args) => {
    const groups = args.at(-1) as Record<string, string | undefined>;
    const local = (groups.idLocal ?? groups.local ?? '').replace(/%2B/gi, '+');
    const domain = groups.idDomain ?? groups.domain;
    const userId =
      `${groups.prefix ?? 'macro'}|${local}@${domain}`.toLowerCase();
    return bytesToHex(sha256(userId));
  });
}

/** `value` with `hashEmails` applied to every string in it, at any depth. */
export function hashEmailsDeep<T>(value: T): T {
  if (typeof value === 'string') return hashEmails(value) as T;
  if (Array.isArray(value)) return value.map(hashEmailsDeep) as T;
  if (value && Object.getPrototypeOf(value) === Object.prototype) {
    return Object.fromEntries(
      Object.entries(value).map(([key, entry]) => [key, hashEmailsDeep(entry)])
    ) as T;
  }
  return value;
}
