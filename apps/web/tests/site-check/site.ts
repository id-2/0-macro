import { statSync } from 'node:fs';
import { resolve } from 'node:path';

function required(name: string): string {
  const value = process.env[name];
  if (!value) {
    throw new Error(`${name} is required; see tests/site-check/README.md`);
  }
  return value;
}

/** The site under test, without a trailing slash, as the report names it. */
export function siteOrigin(): string {
  return new URL(required('SITE_CHECK_URL')).origin;
}

/** The signed-in person's storage state; it is as good as their password. */
export function sessionFile(): string {
  const path = resolve(required('SITE_CHECK_SESSION'));
  if (statSync(path).mode & 0o077) {
    throw new Error('The session file must be private to its owner (0600)');
  }
  return path;
}

export function reportFile(): string {
  return resolve(required('SITE_CHECK_REPORT'));
}

export const WRITES_ALLOWED = process.env.SITE_CHECK_WRITES === '1';
