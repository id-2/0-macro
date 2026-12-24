/**
 * Mailbox sources are read on the owner's computer by the read-only snapshot
 * tool, then uploaded through the same import API as browser files. The
 * browser never receives the source password or token.
 */
export type MailSourceProvider = 'gmail' | 'outlook' | 'imap';

export type MailSourceSettings = {
  provider: MailSourceProvider;
  /** Ignored for Gmail and Outlook, which use their public IMAP endpoints. */
  host: string;
  port: number;
  username: string;
  /** Gmail labels or IMAP folders; empty imports every label or folder. */
  scope: readonly string[];
};

export type MailSourceInvalid = 'host' | 'port' | 'username' | 'scope';

export type MailSourcePlan = {
  /** Body of the private credentials file; the password stays a placeholder. */
  credentials: string;
  commands: readonly string[];
};

export const MAIL_SOURCE_PRESETS: Record<
  Exclude<MailSourceProvider, 'imap'>,
  { host: string; port: number }
> = {
  gmail: { host: 'imap.gmail.com', port: 993 },
  outlook: { host: 'outlook.office365.com', port: 993 },
};

const WORK_DIR = '~/rox-mail-import';
const PASSWORD_PLACEHOLDER = '<app password>';
const TOKEN_PLACEHOLDER = '<OAuth access token>';

/** POSIX single quoting: every value is data, never shell syntax. */
export function shellQuote(value: string): string {
  return /^[\w@%+:,./-][\w@%+=:,./-]*$/u.test(value)
    ? value
    : `'${value.replaceAll("'", `'\\''`)}'`;
}

/** Separate names by commas or new lines; a name keeps its inner spaces. */
export function parseMailSourceScope(text: string): string[] {
  return [
    ...new Set(
      text
        .split(/[\n,]/u)
        .map((name) => name.trim())
        .filter(Boolean)
    ),
  ];
}

export function validateMailSource(
  settings: MailSourceSettings
): MailSourceInvalid | undefined {
  if (
    settings.provider === 'imap' &&
    !/^[a-z0-9](?:[a-z0-9.-]{0,251}[a-z0-9])?$/iu.test(settings.host)
  )
    return 'host';
  if (
    settings.provider === 'imap' &&
    (!Number.isInteger(settings.port) ||
      settings.port < 1 ||
      settings.port > 65535)
  )
    return 'port';
  const username = settings.username.trim();
  if (!username || username.length > 320 || /\p{Cc}/u.test(username))
    return 'username';
  if (settings.scope.some((name) => name.length > 1024 || /\p{Cc}/u.test(name)))
    return 'scope';
  return undefined;
}

/** Names one catch-up, so its local files never mix with an earlier run. */
export function mailCatchUpRun(now: Date): string {
  return now.toISOString().replace(/\.\d+|[-:]/gu, '');
}

/**
 * Commands that snapshot the source, stage it locally and import it into the
 * target mailbox. Gmail is read once from All Mail with its labels; other
 * servers by folder. A job created this way appears in the import history.
 * A catch-up first asks Rox what earlier imports handled and skips that.
 */
export function mailSourcePlan(
  settings: MailSourceSettings,
  target: { linkId: string; apiBase: string; catchUp?: string }
): MailSourcePlan | MailSourceInvalid {
  const invalid = validateMailSource(settings);
  if (invalid) return invalid;
  const source = `rox-${settings.provider}`;
  const run = target.catchUp
    ? `${settings.provider}-${target.catchUp}`
    : settings.provider;
  const snapshot = `${WORK_DIR}/${run}-snapshot`;
  const archive = `${WORK_DIR}/${run}-archive.db`;
  // A plan names its target; another inbox gets its own plan file.
  const plan = `${WORK_DIR}/${run}-${target.linkId}-plan.json`;
  const since = `${WORK_DIR}/${run}-${target.linkId}-since.json`;
  const service = [
    `--api ${shellQuote(target.apiBase)}`,
    `--mailbox ${shellQuote(target.linkId)}`,
  ];
  // `--name=value` keeps a name that starts with `-` an argument value.
  const scope =
    settings.provider === 'gmail'
      ? settings.scope.length
        ? settings.scope.map((label) => `--label=${shellQuote(label)}`)
        : ['--all-labels']
      : settings.scope.length
        ? settings.scope.map((folder) => `--folder=${shellQuote(folder)}`)
        : ['--all-folders'];
  const server =
    settings.provider === 'imap'
      ? [
          `--host ${shellQuote(settings.host.toLowerCase())}`,
          `--port ${settings.port}`,
        ]
      : [];
  return {
    // Microsoft accepts only OAuth for IMAP; the CLI takes its access token.
    credentials: JSON.stringify(
      settings.provider === 'outlook'
        ? { username: settings.username.trim(), bearer: TOKEN_PLACEHOLDER }
        : { username: settings.username.trim(), password: PASSWORD_PLACEHOLDER }
    ),
    commands: [
      // Stop at the first failure instead of importing a stale plan.
      'set -e',
      // A saved file is final: rerunning after an interruption reuses it.
      ...(target.catchUp
        ? [
            [
              `[ -e ${since} ] || python3 tooling/mail_archive/rox_import.py since`,
              since,
              ...service,
              `--credentials ${WORK_DIR}/session.json`,
            ].join(' '),
          ]
        : []),
      [
        'python3 tooling/mail_archive/imap_source.py',
        `--provider ${settings.provider}`,
        ...server,
        `--credentials ${WORK_DIR}/source-credentials.json`,
        `--source ${source}`,
        ...scope,
        ...(target.catchUp ? [`--since ${since}`] : []),
        `--output ${snapshot}`,
      ].join(' '),
      `python3 tooling/mail_archive/archive.py ingest eml ${source} ${snapshot}/eml ${archive}`,
      [
        `[ -e ${plan} ] || python3 tooling/mail_archive/rox_import.py plan`,
        archive,
        plan,
        ...service,
        `--mapping ${snapshot}/.source.json`,
      ].join(' '),
      `python3 tooling/mail_archive/rox_import.py apply ${archive} ${plan} --credentials ${WORK_DIR}/session.json`,
    ],
  };
}
