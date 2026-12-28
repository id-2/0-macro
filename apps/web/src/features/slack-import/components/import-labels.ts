import { formatLocale, type TranslationKey, t } from '@app/lib/i18n';
import type { ImportConversation, ImportJobStatus } from '../context/contracts';
import type { ImportPhase } from '../primitives/import-controller';

type LabelKey = Extract<TranslationKey, `connectorImport.${string}`>;

const JOB_STATUS: Record<ImportJobStatus, LabelKey> = {
  uploading: 'connectorImport.statusUploading',
  processing: 'connectorImport.statusProcessing',
  completed: 'connectorImport.statusCompleted',
  completed_with_errors: 'connectorImport.statusCompletedWithErrors',
  failed: 'connectorImport.statusFailed',
  cancelling: 'connectorImport.statusCancelling',
  cancelled: 'connectorImport.statusCancelled',
};

const CONVERSATION_STATUS: Record<ImportConversation['status'], LabelKey> = {
  awaiting_uploads: 'connectorImport.statusAwaitingUploads',
  queued: 'connectorImport.statusQueued',
  importing: 'connectorImport.statusImporting',
  completed: 'connectorImport.statusCompleted',
  skipped: 'connectorImport.statusSkipped',
  failed: 'connectorImport.statusFailed',
};

const PHASE: Record<ImportPhase, LabelKey> = {
  idle: 'connectorImport.phaseIdle',
  discovering: 'connectorImport.phaseDiscovering',
  selecting: 'connectorImport.phaseSelecting',
  preparing: 'connectorImport.phasePreparing',
  uploading: 'connectorImport.statusUploading',
  interrupted: 'connectorImport.phaseInterrupted',
  finalizing: 'connectorImport.phaseFinalizing',
  cancelling: 'connectorImport.statusCancelling',
  monitoring: 'connectorImport.statusProcessing',
  terminal: 'connectorImport.phaseTerminal',
  disposed: 'connectorImport.phaseTerminal',
};

const SEARCH_STATUS: Record<ImportConversation['searchStatus'], LabelKey> = {
  not_needed: 'connectorImport.searchNotNeeded',
  pending: 'connectorImport.searchPending',
  submitted: 'connectorImport.searchSubmitted',
  completed: 'connectorImport.searchCompleted',
  failed: 'connectorImport.searchFailed',
};

/** The server's `ImportError` and `ImportWarning` codes. */
const REASON: Record<string, LabelKey> = {
  disabled: 'connectorImport.reasonDisabled',
  invalid_input: 'connectorImport.reasonInvalidInput',
  limit_exceeded: 'connectorImport.reasonLimitExceeded',
  unavailable: 'connectorImport.reasonUnavailable',
  admin_required: 'connectorImport.reasonAdminRequired',
  source_mismatch: 'connectorImport.archiveOtherSlackWorkspace',
  conflict: 'connectorImport.reasonConflict',
  upload_mismatch: 'connectorImport.reasonUploadMismatch',
  lease_lost: 'connectorImport.reasonLeaseLost',
  retryable: 'connectorImport.reasonRetryable',
  internal: 'connectorImport.reasonInternal',
  creation_time_from_message: 'connectorImport.warningTimeFromMessage',
  creation_time_from_job: 'connectorImport.warningTimeFromJob',
  unresolvable_direct_message: 'connectorImport.unsupportedDirectMessage',
  target_unavailable: 'connectorImport.warningTargetUnavailable',
  uploads_incomplete: 'connectorImport.warningUploadsIncomplete',
};

/** A status this build doesn't know (a newer server) reads as "Unknown". */
function label(key: LabelKey | undefined): string {
  return t(key ?? 'connectorImport.statusUnknown');
}

export const jobStatusLabel = (status: ImportJobStatus): string =>
  label(JOB_STATUS[status]);

export const conversationStatusLabel = (
  status: ImportConversation['status']
): string => label(CONVERSATION_STATUS[status]);

export const phaseLabel = (phase: ImportPhase): string => label(PHASE[phase]);

export const searchStatusLabel = (
  status: ImportConversation['searchStatus']
): string => label(SEARCH_STATUS[status]);

/** An unknown code is shown as it is, so support can still look it up. */
export function reasonLabel(code: string): string {
  const key = REASON[code];
  return key ? t(key) : t('connectorImport.reasonOther', { code });
}

export function formatBytes(bytes: number): string {
  const units = ['byte', 'kilobyte', 'megabyte', 'gigabyte'] as const;
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return new Intl.NumberFormat(formatLocale(), {
    style: 'unit',
    unit: units[unit],
    unitDisplay: 'short',
    maximumFractionDigits: unit > 0 && value < 10 ? 1 : 0,
  }).format(value);
}
