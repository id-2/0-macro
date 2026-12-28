export default {
  loadingSlackImport: 'Loading Slack import',
  bringSlackToRox: 'Bring Slack to Rox',
  importFromSlack: 'Import from Slack',
  chooseHowToStart: 'Choose how to get started.',
  uploadSlackExportDescription:
    'Upload a Slack export to bring your history with you.',
  importWithHistory: 'Import with history',
  recommended: 'Recommended',
  slackHistoryImportDetails:
    'Channels, messages and threads. Requires an export from a Slack admin.',
  loadingImportSettings: 'Loading import settings',
  importProgressRefreshFailed:
    'Progress could not be refreshed. Imports already running on the server continue.',
  options: 'Options',
  includeMessageHistory: 'Include message history',
  messageHistoryDetails:
    'Messages, threads and reactions. Files and attachments are not imported.',
  teamSource: 'Team source',
  archiveSource: 'Archive source',
  members: 'Members',
  membersMatchedByEmail: 'matched by email',
  membersAttributedBySlackName: 'attributed by Slack name',
  slackExportBelongsToTeam: "This export belongs to my team's Slack workspace.",
  oneSlackWorkspacePerTeam:
    'This team can only import from one Slack workspace.',
  howImportsWork: 'How imports work',
  importsWorkDetails:
    'Only selected conversations are uploaded. Keep this page open until uploads finish. Encrypted, multi-volume and ZIP64 archives are not supported.',
  importsPrivacyDetails:
    'Public Slack channels become Team channels with explicit members, never globally public. Existing channel names, roles and membership history are preserved. External email addresses can become channel members; a DM needs two distinct email-bearing members and never adds you as a third.',
  refreshProgress: 'Refresh progress',
  archive: 'Archive',
  slackExportZip: 'Slack export ZIP',
  dropSlackExportZip: 'Drop your Slack export ZIP here',
  readingArchive: 'Reading archive…',
  chooseZipFile: 'Choose ZIP file',
  slackExportOwnerRequirement:
    "A Slack workspace owner or admin must provide the export. Files and attachments aren't included.",
  howToExportFromSlack: 'How to export from Slack',
  jobHistory: 'Job history',
  noOlderImports: 'No older imports.',
  noImportsForTeam: 'No imports yet for this team.',
  conversationSingular: 'conversation',
  conversationsPlural: 'conversations',
  withHistory: 'With history',
  withoutHistory: 'Without history',
  newestImports: 'Newest imports',
  olderImports: 'Older imports',
  unknownSlackWorkspace: 'Unknown',
  slackSourceNotBound: 'Not yet bound',
  confirmedUnknownWorkspace: 'Previously confirmed unknown workspace',
  importResultsRefreshFailed:
    'Import results are saved, but channel lists could not be refreshed.',
  actionCouldNotBeCompleted: 'The action could not be completed.',
  cancelProgressNotConfirmed:
    'Cancellation was not confirmed. Refresh progress or retry cancel.',
  temporaryArchiveCleanupFailed:
    'Temporary archive storage could not be removed.',
  importCreatedTrackingFailed:
    'Import created; progress tracking could not be started.',
  archiveUnreadableChooseNewFile:
    'The archive could not be read. Choose a new file.',
  confirmSlackSourceBinding:
    'Confirm the Slack source binding before importing.',
  archiveOtherSlackWorkspace:
    'The archive belongs to a different Slack workspace.',
  selectSupportedConversationsWithinLimit:
    'Select supported conversations within the import limit.',
  localFileProtectionFailed: 'The local file could not be protected.',
  importReceiptRecoveryFailed:
    'The job receipt could not be recovered. Retry with the same import.',
  finalizationNotConfirmed: 'Finalization was not confirmed. Retry or cancel.',
  cancellationNotConfirmed: 'Cancellation was not confirmed. Retry cancel.',
  progressRefreshFailed:
    'Progress could not be refreshed. The server import may still be running.',
  slackExport: 'Slack export',
  slackImportCardDescription:
    "Import your team's channels and message history from a Slack export into Channels.",
  importSlack: 'Import Slack',
  connected: 'Connected',
  connect: 'Connect',
  connecting: 'Connecting…',
  importFrom: 'Import from',
  import: 'Import',
  conversations: 'Conversations',
  showArchivedConversations: 'Show archived conversations',
  filterConversations: 'Filter conversations',
  selectAllVisibleConversations: 'Select all visible conversations',
  selected: { other: '{{count}} selected' },
  clearVisibleSelection: 'Clear visible selection',
  noMatchingConversations: 'No matching conversations.',
  filteringDoesNotClearSelection:
    'Filtering never clears your selection. Message counts are available after import.',
  sourceMembers: {
    one: '{{count}} source member',
    other: '{{count}} source members',
  },
  archived: 'Archived',
  unsupportedDirectMessage:
    'Unavailable: a DM needs exactly two distinct members with email addresses.',
  publicChannels: 'Public channels',
  teamChannels: 'Team channels',
  privateChannels: 'Private channels',
  directMessages: 'Direct messages',
  groupDms: 'Group DMs',
  connectProvider: 'Connect {{name}}',
  importFromProvider: 'Import from {{name}}',
  createOrImportChannels: 'Create or import channels',
  importSlackChannelsPitch:
    'Import Slack channels and members, with or without message history.',
  connectSlackDescription:
    'Connect Slack to pick channels with the agent, or upload an export to bring history.',
  channels: 'channels',
  openChannel: 'Open channel',
  importProgress: 'Import progress',
  progress: 'Progress',
  importChannelsWithoutHistory: 'Import channels without history',
  importChannelsWithoutHistoryDetails:
    'Copy public channels and teammates. No Slack admin role needed.',
  closeDialog: 'Close',
  cancelImport: 'Cancel import',
  back: 'Back',
  chooseAnotherArchive: 'Choose another archive',
  importSelectedChannels: 'Import selected channels ({{count}})',
  recoverJobReceipt: 'Recover job receipt',
  finalizeWithSkips: 'Finalize with skips',
  recoveredWithoutArchive:
    'Progress was recovered without the archive, and uploads do not resume after a reload. Finalize with skips to process the verified conversations, or cancel and start a new import.',
  previousImports: 'Previous imports',
  confirmSourceLabel:
    "I confirm this archive belongs to this team's Slack workspace, including when its identity is unknown.",
  accessTitle: 'What Rox gets and imports',
  accessReads: 'Reads from Slack',
  accessReadsDetails:
    'The list of channels, their names and purposes, members, and members’ names and email addresses.',
  accessCreates: 'Creates in Rox',
  accessCreatesDetails:
    'Only the channels you pick. You confirm the list before anything is created.',
  accessLeaves: 'Does not import',
  accessLeavesDetails:
    'Message history, direct messages and files. History comes only from an export.',
  accessConsent:
    'Slack shows the exact permissions before you connect. Connecting does not start an import.',
  slackHandoffInput: 'Import my Slack channels into Rox.',
  filesHeadline: 'Import files into Drive',
  filesPitch:
    'Your native documents and files live in Drive. Import copies from Notion, Google Drive, Dropbox, and more.',
  filesAction: 'Import files',
  filesDialogDescription:
    'Connect an app, then pick what to bring into your Drive with the agent.',
  filesDismiss: 'Dismiss file import',
  filesAppsLabel: 'Apps to import files from',
  tasksHeadline: 'Bring your tasks to Rox',
  tasksPitch:
    'Import issues and tasks from Linear, Jira, Asana, GitHub, and more.',
  tasksAction: 'Import tasks',
  tasksDialogDescription:
    'Connect an app, then pick which tasks to bring over with the agent.',
  tasksDismiss: 'Dismiss task import',
  tasksAppsLabel: 'Apps to import tasks from',
  crmHeadline: 'Bring your customers to Rox',
  crmPitch: 'Import companies and contacts from HubSpot, Salesforce, and more.',
  crmAction: 'Import customers',
  crmDialogDescription:
    'Connect an app, and the agent brings its companies and contacts into your CRM.',
  crmDismiss: 'Dismiss customer import',
  crmAppsLabel: 'Apps to import customers from',
  channelsHeadline: 'Create or import channels',
  channelsPitch:
    'Import Slack channels and members, with or without message history.',
  channelsAction: 'Import from Slack',
  channelsDialogDescription:
    'Connect Slack to pick channels with the agent, or upload an export to bring history.',
  channelsDismiss: 'Dismiss Slack import',
  channelsAppsLabel: 'Apps to import channels from',
  detailPagesAndWikis: 'Pages and wikis',
  detailDocsPdfsAndFiles: 'Docs, PDFs, and files',
  detailFilesAndFolders: 'Files and folders',
  detailSpacesAndPages: 'Spaces and pages',
  detailIssues: 'Issues',
  detailTasks: 'Tasks',
  detailCards: 'Cards',
  detailItems: 'Items',
  detailCompaniesContactsAndDeals: 'Companies, contacts and deals',
  detailCompaniesPeopleAndDeals: 'Companies, people and deals',
  detailAccountsAndContacts: 'Accounts and contacts',
  detailLeadsAndContacts: 'Leads and contacts',
  detailRecordsFromABase: 'Records from a base',
  detailChannels: 'Channels',
  securityNote: 'Encrypted in transit and at rest.',
  connectNamed: 'Connect {{name}}',
  importFromNamed: 'Import from {{name}}',
  connectFailed: 'Couldn’t connect {{name}}',
};
