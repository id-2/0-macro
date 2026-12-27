import type { Result } from 'neverthrow';
import type { Accessor } from 'solid-js';
import type {
  MailImportAction,
  MailImportFailure,
  MailImportItemReceipt,
  MailImportJob,
  MailImportPlan,
  MailImportRollback,
} from '../core/mail-import';

export type MailImportSource = {
  create(
    plan: MailImportPlan,
    signal: AbortSignal
  ): Promise<Result<MailImportJob, MailImportFailure>>;
  get(
    id: string,
    signal: AbortSignal
  ): Promise<Result<MailImportJob, MailImportFailure>>;
  control(
    id: string,
    action: MailImportAction,
    signal: AbortSignal
  ): Promise<Result<MailImportJob, MailImportFailure>>;
  /** Returns only the uploaded occurrence; the full job stays behind `get`. */
  upload(
    id: string,
    key: string,
    file: File,
    signal: AbortSignal
  ): Promise<Result<MailImportItemReceipt, MailImportFailure>>;
  /** Reads one occurrence's outcome without resending its bytes. */
  item(
    id: string,
    key: string,
    signal: AbortSignal
  ): Promise<Result<MailImportItemReceipt, MailImportFailure>>;
  /** Counts what a rollback would remove and lists what it would keep. */
  previewRollback(
    id: string,
    signal: AbortSignal
  ): Promise<Result<MailImportRollback, MailImportFailure>>;
  /** Removes the import's unchanged messages. Repeating it is safe. */
  rollBack(
    id: string,
    signal: AbortSignal
  ): Promise<Result<MailImportRollback, MailImportFailure>>;
};

/** Only bounded categories, opaque IDs and counts may cross this diagnostic port. */
export type MailImportPhase = {
  name:
    | 'hash'
    | 'plan'
    | 'load'
    | 'control'
    | 'upload'
    | 'reconcile'
    | 'refresh'
    | 'rollback_preview'
    | 'rollback';
  jobId: string;
  bytes?: number;
  count?: number;
  action?: MailImportAction;
};

export type MailImportTraceContext = {
  run<T>(work: () => T): T;
  failed(failure: MailImportFailure): void;
  cancelled(): void;
};

export type MailImportTrace = <T>(
  phase: MailImportPhase,
  work: (context: MailImportTraceContext) => Promise<T>
) => Promise<T>;

export type MailImportHistory = {
  jobs: Accessor<readonly MailImportJob[]>;
  loading: Accessor<boolean>;
  failed: Accessor<boolean>;
  fetching: Accessor<boolean>;
  paused: Accessor<boolean>;
  hasMore: Accessor<boolean>;
  loadingMore: Accessor<boolean>;
  loadMoreFailed: Accessor<boolean>;
  refresh(): void;
  loadMore(): void;
};

export type MailImportInbox = { id: string; address: string };

/** Display state contains no file handles, transport types or query clients. */
export type MailImportDisplay =
  | { kind: 'idle' }
  | { kind: 'hashing'; done: number; total: number }
  | { kind: 'planning' | 'loading' }
  | {
      kind: 'failed';
      failure: MailImportFailure;
      planTargetLinkId?: string;
    }
  | {
      kind: 'job';
      job: MailImportJob;
      available: number;
      busy: 'uploading' | 'controlling' | 'rolling-back' | undefined;
      failure?: MailImportFailure;
      /** Awaiting the owner's confirmation, or being carried out. */
      rollback?: MailImportRollback;
    };
