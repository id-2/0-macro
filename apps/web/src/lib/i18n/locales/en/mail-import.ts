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
  itemAlreadyPresent: 'Already here from an earlier import',
  itemRolledBack: 'Removed by the rollback',
  itemKept:
    'Changed or used after the import, or part of a later import, so the rollback kept it',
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
  alreadyPresent: {
    one: '{{count}} message was already here from an earlier import and was not copied again.',
    other:
      '{{count}} messages were already here from an earlier import and were not copied again.',
  },
  catchUp: 'Catch up',
  catchUpTitle: 'Import what arrived since',
  catchUpDescription:
    'Choose the same provider, address and server as before. Messages from earlier imports are skipped, also the ones you deleted here. Messages removed by a rollback are imported again.',
  catchUpResult:
    'The new messages appear as a separate import in the history below. “nothing_new” means the old mailbox has nothing more to import. “source_not_imported_before” means that the provider, address or server differs from the earlier import.',
  rollBack: 'Roll back',
  rollbackTitle: 'Remove the messages of this import?',
  rollbackRemovable: {
    one: '{{count}} message copied by this import will be deleted from Rox. The old mailbox is not touched.',
    other:
      '{{count}} messages copied by this import will be deleted from Rox. The old mailbox is not touched.',
  },
  rollbackAlreadyPresent: {
    one: '{{count}} message from an earlier import stays.',
    other: '{{count}} messages from earlier imports stay.',
  },
  rollbackKept: {
    one: '{{count}} message was changed or used after the import, or belongs to a later import, and stays:',
    other:
      '{{count}} messages were changed or used after the import, or belong to a later import, and stay:',
  },
  rollbackConfirm: {
    one: 'Delete {{count}} message',
    other: 'Delete {{count}} messages',
  },
  rollbackDismiss: 'Keep messages',
  rollbackResult:
    'Rolled back: {{removed}} removed · {{kept}} kept because they were changed, used or belong to a later import',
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
  sourceProvider: 'Move from another mailbox',
  sourceDescription:
    'Your computer reads the old mailbox without changing it and uploads the mail here. Gmail messages arrive once with all their labels; folders keep their tree. Drafts are filed under Drafts and never sent.',
  sourceGmail: 'Gmail or Google Workspace',
  sourceOutlook: 'Outlook or Microsoft 365',
  sourceImap: 'Another IMAP server',
  sourceServer: 'Server: {{server}}',
  sourceHost: 'IMAP server',
  sourcePort: 'Port',
  sourceUsername: 'Mailbox address',
  sourceLabels: 'Labels (empty: all mail)',
  sourceFolders: 'Folders (empty: all folders)',
  sourceScopeHint: 'One name per line or separated by commas',
  sourceInvalidHost: 'Enter the IMAP server name.',
  sourceInvalidPort: 'Enter a port from 1 to 65535.',
  sourceInvalidUsername: 'Enter the mailbox address.',
  sourceInvalidScope:
    'A folder or label name is too long or contains control characters.',
  sourceStepCredentials:
    '1. Run mkdir -m 700 -p ~/rox-mail-import. Create an app password at the old provider and save this as ~/rox-mail-import/source-credentials.json with it, then run chmod 600 on the file:',
  sourceStepToken:
    '1. Run mkdir -m 700 -p ~/rox-mail-import. Microsoft accepts only sign-in tokens for IMAP: save this as ~/rox-mail-import/source-credentials.json with an OAuth access token for IMAP, then run chmod 600 on the file:',
  sourceStepSession:
    '2. Save {"bearer":"<your session token>"} as ~/rox-mail-import/session.json, also with chmod 600.',
  sourceStepRun: '3. Run these commands from a copy of the Rox repository:',
  sourceStepResult:
    'The import appears in the history below. One run imports at most 1,000 messages; choose folders or labels to split a larger mailbox. Rerun the same commands after an interruption; nothing is imported twice.',
};
