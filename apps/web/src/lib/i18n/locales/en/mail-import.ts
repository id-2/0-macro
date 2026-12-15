export default {
  title: 'Import mail',
  description:
    'Copy EML files into your Rox inbox. Original messages and attachments are stored in Rox.',
  destination: 'Destination inbox',
  inboxAccess:
    'These messages inherit access to the destination inbox. Anyone with access to that inbox can read them.',
  noInbox: 'A Rox inbox is required',
  noInboxDescription:
    'Set up your Rox mailbox above before importing historical mail.',
  loadingInboxes: 'Loading inboxes',
  inboxesFailed: 'Could not load destination inboxes.',
  retryInboxes: 'Retry inboxes',
  archiveFiles: 'EML files',
  limits:
    'Up to 1,000 files, 32 MiB per message and 2 GiB in total. IMAP, MBOX and Proton exports use the archive transfer tool.',
  chooseFiles: 'Choose EML files',
  reselectFiles: 'Choose remaining files',
  checkingFiles: 'Checking files',
  localCheck:
    'File contents are checked on this device. Filenames, sizes and hashes are saved with the plan. Message content is uploaded after you confirm.',
  checkedCount: { other: '{{count}} of {{total}} files checked' },
  loadingPlan: 'Loading import plan',
  planned: 'Ready to import',
  running: 'Import in progress',
  paused: 'Import paused',
  completed: 'Import completed',
  cancelled: 'Remaining import cancelled',
  unavailable: 'Import state unavailable',
  files: 'Import files and results',
  itemPending: 'Waiting for upload',
  itemImported: 'Imported',
  itemDeleted:
    'Imported message was later deleted; retries will not recreate it.',
  itemFailed:
    'This message could not be imported. Check the EML file before starting a new import.',
  openMessage: 'Open message',
  destinationUnavailable: 'Destination inbox is no longer available',
  progress: { other: '{{count}} of {{total}} processed' },
  resultCounts:
    '{{imported}} imported · {{failed}} failed · {{pending}} remaining',
  planDetails: {
    one: '{{count}} message, {{bytes}}. Messages are imported as read and without a star. Equal files remain separate occurrences.',
    other:
      '{{count}} messages, {{bytes}}. Messages are imported as read and without a star. Equal files remain separate occurrences.',
  },
  fallbackDate:
    'The message date is used when available. Otherwise the import date is {{date}}.',
  keepTabOpen:
    'Keep this tab open while uploading. Closing it stops further uploads. You can return and select the remaining files; their contents must match the saved plan.',
  matchedFiles: {
    one: '{{count}} selected file matches a remaining message ({{pending}} remaining).',
    other:
      '{{count}} selected files match remaining messages ({{pending}} remaining).',
  },
  failedFilesRemain:
    'Failed files were not imported. Correct them before creating a new import; completed imports cannot be resumed.',
  confirm: {
    one: 'Import {{count}} message',
    other: 'Import {{count}} messages',
  },
  continue: {
    one: 'Continue with {{count}} message',
    other: 'Continue with {{count}} messages',
  },
  pause: 'Pause',
  cancel: 'Cancel remaining import',
  refresh: 'Refresh',
  closeDetails: 'Back to imports',
  retryPlan: 'Retry this plan',
  history: 'Import history',
  loadingHistory: 'Loading imports',
  noHistory: 'No imports yet.',
  historyPaused:
    'Waiting for a connection. Import history will continue loading automatically.',
  historyFailed:
    'Could not refresh imports. Previously loaded results are kept.',
  loadOlder: 'Load older imports',
  loadingOlder: 'Loading older imports',
  retryOlder: 'Retry older imports',
  olderHistoryFailed:
    'Could not load older imports. Previously loaded results are kept.',
  historyEntry: {
    one: '{{count}} message · {{date}}',
    other: '{{count}} messages · {{date}}',
  },
  viewImport: 'View import',
  noFiles: 'Select at least one EML file.',
  invalidFiles:
    'Choose non-empty EML files with filenames up to 255 bytes and no control characters. Other archive formats use the transfer tool.',
  tooManyFiles: 'Choose no more than 1,000 EML files per import.',
  fileTooLarge: 'An EML file exceeds the 32 MiB limit.',
  archiveTooLarge: 'The selected files exceed the 2 GiB total limit.',
  readFailed: 'A file could not be read. Select the files again.',
  requestFailed:
    'The request could not be confirmed. Refresh the saved import before continuing; a message may already have been stored.',
  filesMissing:
    'Select the remaining EML files. Their sizes and contents must match the saved plan.',
};
