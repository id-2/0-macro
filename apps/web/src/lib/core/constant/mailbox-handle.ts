export const ROX_MAIL_DOMAIN = 'rox.one';

/** Service, operations, and `rox-one-web` route names reserved by Rox. */
export const RESERVED_HANDLES: Record<string, true> = {
  postmaster: true,
  abuse: true,
  admin: true,
  administrator: true,
  root: true,
  support: true,
  noreply: true,
  'no-reply': true,
  dmarc: true,
  security: true,
  hostmaster: true,
  webmaster: true,
  'mailer-daemon': true,
  info: true,
  billing: true,
  help: true,
  rox: true,
  team: true,
  system: true,
  mail: true,
  www: true,
  api: true,
  mx: true,
  smtp: true,
  imap: true,
  jmap: true,
  autoconfig: true,
  autodiscover: true,
  'mta-sts': true,
  sales: true,
  legal: true,
  privacy: true,
  news: true,
  newsletter: true,
  bounce: true,
  bounces: true,
  devnull: true,
  nobody: true,
  test: true,
  official: true,
  staff: true,
  owner: true,
  // rox-one-web site routes and service paths
  app: true,
  login: true,
  account: true,
  docs: true,
  download: true,
  terms: true,
  pricing: true,
  status: true,
  posts: true,
  calls: true,
  tasks: true,
  calendar: true,
  forms: true,
  crm: true,
  spreadsheets: true,
  agents: true,
  canvas: true,
  routines: true,
  github: true,
  partners: true,
  skills: true,
  documents: true,
  jobs: true,
  drive: true,
  email: true,
  channels: true,
  snippets: true,
  databases: true,
  'booking-links': true,
  'delete-account': true,
  'replace-apps': true,
};

/** [a-z0-9._-], 3–32 chars, no leading/trailing dot, no `..`, not reserved. */
export function isAllowedHandle(handle: string): boolean {
  return (
    /^[a-z0-9._-]{3,32}$/.test(handle) &&
    !handle.startsWith('.') &&
    !handle.endsWith('.') &&
    !handle.includes('..') &&
    RESERVED_HANDLES[handle] !== true
  );
}

export function mailboxAddress(handle: string): string {
  return `${handle}@${ROX_MAIL_DOMAIN}`;
}
