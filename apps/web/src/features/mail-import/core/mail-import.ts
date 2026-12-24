/** Historical mail is copied into an existing inbox; it is not a live connection. */
export type MailImportState =
  | 'planned'
  | 'running'
  | 'paused'
  | 'completed'
  | 'cancelled'
  | 'unavailable';

export type MailImportAction = 'start' | 'pause' | 'resume' | 'cancel';

/** One selected occurrence. Identical messages keep separate keys. */
export type MailFileDigest = {
  key: string;
  filename: string;
  sha256: string;
  size: number;
};

export type MailImportItem = MailFileDigest & {
  state: 'pending' | 'imported' | 'failed' | 'unavailable';
  threadId?: string;
  deleted: boolean;
  /** An earlier import created the message; this one only found it there. */
  alreadyPresent: boolean;
  /** What a rollback decided for a message this import created. */
  rollback?: 'removed' | 'kept' | 'unavailable';
  error?: string;
};

/** Where a job's messages came from, when the owner can catch up from it. */
export type MailImportOrigin = 'gmail' | 'imap';

/** Counts before a rollback; kept messages were changed or used since. */
export type MailImportRollback = {
  jobId: string;
  removable: number;
  alreadyDeleted: number;
  alreadyPresent: number;
  kept: readonly { key: string; filename: string }[];
};

/** Only the fields the import screen consumes, projected by its API adapter. */
export type MailImportJob = {
  id: string;
  targetLinkId: string;
  state: MailImportState;
  items: readonly MailImportItem[];
  fallbackReceivedAt: string;
  createdAt: string;
  origin?: MailImportOrigin;
  rolledBackAt?: string;
};

/** The server outcome of one occurrence; it carries no whole-job counts. */
export type MailImportItemReceipt = {
  jobId: string;
  targetLinkId: string;
  state: MailImportState;
  item: MailImportItem;
};

const TERMINAL_JOB_STATES: readonly MailImportState[] = [
  'completed',
  'cancelled',
];

/**
 * Merge one occurrence receipt into a known immutable job. A receipt for
 * another job, target or occurrence, or one whose frozen entry differs, is
 * rejected rather than applied. Receipts carry no ordered revision, so a late
 * one never reopens a finished job, returns a settled occurrence to pending,
 * or clears a deletion marker.
 */
export function applyMailImportReceipt(
  job: MailImportJob,
  receipt: MailImportItemReceipt
): MailImportJob | undefined {
  if (receipt.jobId !== job.id || receipt.targetLinkId !== job.targetLinkId)
    return undefined;
  const { item } = receipt;
  const known = job.items.find((entry) => entry.key === item.key);
  if (
    !known ||
    known.filename !== item.filename ||
    known.sha256 !== item.sha256 ||
    known.size !== item.size
  )
    return undefined;
  const settled = known.state !== 'pending' && item.state === 'pending';
  const merged = settled
    ? { ...known, deleted: known.deleted || item.deleted }
    : { ...item, deleted: known.deleted || item.deleted };
  return {
    ...job,
    state: TERMINAL_JOB_STATES.includes(job.state) ? job.state : receipt.state,
    items: job.items.map((entry) => (entry === known ? merged : entry)),
  };
}

/** Whether a finished import still has messages of its own to take back. */
export function canRollBackMailImport(job: MailImportJob): boolean {
  return (
    TERMINAL_JOB_STATES.includes(job.state) &&
    !job.rolledBackAt &&
    job.items.some(
      (item) =>
        item.state === 'imported' &&
        !item.alreadyPresent &&
        !item.deleted &&
        !item.rollback
    )
  );
}

/** Only a finished import from another mailbox has a position to go on from. */
export function mailImportCatchUpOrigin(
  job: MailImportJob
): MailImportOrigin | undefined {
  return job.state === 'completed' ? job.origin : undefined;
}

export type MailImportPlan = {
  id: string;
  targetLinkId: string;
  files: readonly MailFileDigest[];
  fallbackReceivedAt: string;
};

export type MailImportFailure =
  | 'no-files'
  | 'invalid-files'
  | 'too-many-files'
  | 'file-too-large'
  | 'archive-too-large'
  | 'read-failed'
  | 'request-failed'
  | 'files-missing';

// Client memory/upload ceilings. The service independently enforces its limits.
export const MAX_EML_BYTES = 32 * 1024 * 1024;
export const MAX_EML_FILES = 1000;
export const MAX_ARCHIVE_BYTES = 2 * 1024 * 1024 * 1024;

export function validateMailFiles(
  files: readonly { name: string; size: number }[]
): MailImportFailure | undefined {
  if (files.length === 0) return 'no-files';
  if (files.length > MAX_EML_FILES) return 'too-many-files';
  if (
    files.some(
      (file) =>
        !file.name.toLowerCase().endsWith('.eml') ||
        new TextEncoder().encode(file.name).byteLength > 255 ||
        /\p{Cc}/u.test(file.name) ||
        !Number.isSafeInteger(file.size) ||
        file.size <= 0
    )
  )
    return 'invalid-files';
  if (files.some((file) => file.size > MAX_EML_BYTES)) return 'file-too-large';
  if (files.reduce((bytes, file) => bytes + file.size, 0) > MAX_ARCHIVE_BYTES)
    return 'archive-too-large';
  return undefined;
}

/**
 * Consume a selected occurrence once. A single file cannot satisfy two equal
 * pending occurrences. Previously imported items need no file on resume.
 */
export function matchPendingMailFiles(
  job: MailImportJob,
  files: readonly MailFileDigest[]
): { itemKey: string; fileKey: string }[] {
  const available = [...files];
  const matches: { itemKey: string; fileKey: string }[] = [];
  for (const item of job.items) {
    if (item.state !== 'pending') continue;
    const index = available.findIndex(
      (file) => file.sha256 === item.sha256 && file.size === item.size
    );
    if (index < 0) continue;
    const [file] = available.splice(index, 1);
    matches.push({ itemKey: item.key, fileKey: file.key });
  }
  return matches;
}

export function mailImportProgress(job: MailImportJob) {
  const imported = job.items.filter((item) => item.state === 'imported').length;
  const failed = job.items.filter((item) => item.state === 'failed').length;
  const pending = job.items.filter((item) => item.state === 'pending').length;
  const alreadyPresent = job.items.filter((item) => item.alreadyPresent).length;
  const removed = job.items.filter(
    (item) => item.rollback === 'removed'
  ).length;
  const kept = job.items.filter((item) => item.rollback === 'kept').length;
  const bytes = job.items.reduce((sum, item) => sum + item.size, 0);
  return {
    imported,
    failed,
    pending,
    alreadyPresent,
    removed,
    kept,
    total: job.items.length,
    bytes,
  };
}
