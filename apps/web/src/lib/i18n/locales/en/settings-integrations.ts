export default {
  // Shown on Agents, agent sessions, Home and at the top of Settings →
  // Integrations while our connector provider for third-party AI connections
  // (MCPs) is down
  pipedreamOutage:
    'We are currently experiencing an upstream issue with third party AI connections (MCPs).',
  // The failure toast for connecting a catalog app while that provider is down
  pipedreamConnectFailed:
    'This connector is unavailable while we resolve an issue with a third party connections provider',

  // Settings → Integrations: the page's title and the way back to it
  title: 'Integrations',
  description:
    'Mail, calendars, repositories and apps that Rox and your agents can work with.',
  // Shown in place of the list, and above it, while its data can't be read
  loading: 'Loading integrations',
  loadFailed:
    'Couldn’t check your connections, so their status is unknown. Nothing was disconnected.',
  search: 'Search integrations',
  noMatches: 'No integrations match “{{query}}”.',
  noneInFilter: 'Nothing here yet.',
  addCustom: 'Add MCP server',
  // The filter above the list, by how an integration works; beside its
  // options, one line on what the chosen kind means
  filterLabel: 'Show integrations',
  filterAll: 'All',
  filterConnected: 'Connected',
  filterNative: 'Built in',
  filterMcp: 'MCP',
  filterNativeHint:
    'Rox itself works with these services: it syncs their data or uses it on its own pages.',
  filterMcpHint:
    'Agents call these apps through an MCP server when you ask them to. Nothing is copied into Rox until you import it.',
  // The list's column headings
  columnName: 'Name',
  columnConnection: 'Works through',
  columnStatus: 'Status',
  columnActions: 'Actions',
  // How an integration works, on its row and in its details
  kindNative: 'Built into Rox',
  kindMcp: 'MCP server',

  // A connection's status word on the list and its detail page
  statusConnected: 'Connected',
  statusDisabled: 'Disabled',
  statusOff: 'Off',
  statusPaused: 'Paused',
  statusNotConnected: 'Not connected',
  statusNeedsAttention: 'Needs attention',
  statusNeedsReconnecting: 'Needs reconnecting',
  statusReconnectRequired: 'Reconnect required',
  statusSignInRequired: 'Sign in required',
  statusMoreAccessNeeded: 'More access needed',
  // Granola connected, but its meetings aren't syncing
  statusMeetingsDontSync: 'Connected · Meetings don’t sync',
  // The status is being read, or could not be read
  statusChecking: 'Checking…',
  statusUnknown: 'Unknown',
  // Setup instructions, which have no connection to report
  statusSetUpSeparately: 'Set up separately',
  // An email row: its inboxes' sync, worst first
  statusSyncing: 'Connected · Syncing',
  statusSyncError: 'Sync error',
  statusSyncOff: 'Sync is off',
  statusMailboxUnavailable: 'Mailbox unavailable',
  statusRemoving: 'Removing data…',
  // The status of an email row with more than one account connected
  accountCount: { one: '{{count}} account', other: '{{count}} accounts' },

  // Actions on a row and in its menu
  connect: 'Connect',
  connectNamed: 'Connect {{name}}',
  connectingNamed: 'Connecting {{name}}',
  addAccount: 'Add account',
  connectGmailNamed: 'Connect a Google Workspace account',
  connectOutlookNamed: 'Connect an Outlook account',
  connectImapNamed: 'Connect an IMAP inbox',
  manage: 'Manage',
  manageNamed: 'Manage {{name}}',
  reconnect: 'Reconnect',
  reconnectNamed: 'Reconnect {{app}}',
  grantAccess: 'Grant access',
  signIn: 'Sign in',
  signInNamed: 'Sign in to {{name}}',
  enable: 'Enable',
  disable: 'Disable',
  resume: 'Resume',
  setUp: 'Set up',
  importAction: 'Import',
  importNamed: 'Import from {{name}}',
  configureGithubApp: 'Configure GitHub App',
  agentTools: 'Agent tools',
  more: 'More actions',
  // Opens the details of a row, by its accessible name
  details: 'Details',
  detailsNamed: 'Details: {{name}}',

  // The confirmation for disconnecting a connection: its title, its text
  // ({{app}} is the app's or server's name) and its button
  disconnectTitle: 'Disconnect from Rox',
  disconnectNamed: 'Disconnect {{app}}',
  disconnectBody: 'Disconnect {{app}}?',
  disconnectConfirm: 'Disconnect',
  // The confirmation for GitHub, whose connection is the account link
  disconnectGithubBody:
    'Disconnect GitHub? This unlinks your GitHub account from Rox, which pull request features also use.',
  // The confirmation for removing a server or connector that isn't connected
  removeTitle: 'Remove',
  removeBody: 'Remove {{app}}?',
  removeConfirm: 'Remove',

  // Toasts on a connection's actions ({{name}} is the app's name)
  connectedToast: '{{name}} connected',
  connectFailed: 'Failed to connect {{name}}',
  disconnectFailed: 'Failed to disconnect',
  disconnectNamedFailed: 'Failed to disconnect {{name}}',
  removeFailed: 'Failed to remove',
  updateConnectorFailed: 'Failed to update connector',
  updateServerFailed: 'Failed to update server',
  addServerFailed: 'Failed to add server',

  // The dialog that adds an MCP server by URL, and the one that renames it
  addServerTitle: 'Add MCP server',
  addServerHint:
    'Agents will be able to call this server’s tools. Add only servers you trust.',
  serverName: 'Name',
  serverNamePlaceholder: 'My MCP server',
  serverUrl: 'URL',
  adding: 'Adding…',
  saving: 'Saving…',
  save: 'Save',

  // What each row offers
  gmailDescription:
    'Sync Gmail or Google Workspace inboxes into Email and Calendar.',
  outlookDescription:
    'Sync Outlook.com or Microsoft 365 inboxes into Email and Calendar.',
  imapDescription: 'Read and send email through your existing mail server.',
  githubDescription:
    'Pull request reviews and status in Rox, and repository access for agents.',
  granolaDescription:
    'Import Granola meetings into Calls to make transcripts available to agents and team-level memory.',
  linearDescription:
    'Rox AI can create, read, and update Linear issues without leaving Rox.',
  notionDescription: 'Rox AI can search your pages and wikis.',
  slackDescription: 'Rox AI can search conversations and post updates for you.',
  githubAgentDescription:
    'Rox AI can answer questions about your repos, pull requests, and issues.',
  // The row for using Rox from AI apps through its MCP server
  macroMcpName: 'Claude Code, Codex, and ChatGPT',
  macroMcpDescription:
    'Use your Rox workspace from Claude Code, Codex, ChatGPT, Claude.ai, and IDEs through the Rox MCP server.',
  macroMcpSetUpNamed: 'Set up Rox in AI apps',
  // The row for pairing the user's computer to run coding agents
  localAgentsName: 'Coding agents on your computer',
  localAgentsDescription:
    'Pair your computer so Rox agents run on Claude Code, Codex, OpenCode, OpenClaw, or Hermes there, with each session streamed into Rox.',
  localAgentsSetUpNamed: 'Set up local agents',
  // Any other app: agents use it, and what Rox can import from it
  // ({{items}} is what comes over, such as "Pages and wikis")
  agentAppDescription:
    'Agents can use {{name}} when you ask them to. Nothing is copied into Rox.',
  importFilesDescription:
    'Can be imported into your Drive: {{items}}. Or connect {{name}} so agents can use it without copying anything.',
  importTasksDescription:
    'Can be imported into Tasks: {{items}}. Or connect {{name}} so agents can use it without copying anything.',
  importCrmDescription:
    'Can be imported into the CRM: {{items}}. Or connect {{name}} so agents can use it without copying anything.',
  importChannelsDescription:
    'Can be imported into Rox: {{items}}. Or connect {{name}} so agents can use it without copying anything.',

  // The app catalog at the end of the list, as it loads page by page
  catalogLoading: 'Loading apps',
  catalogFailed: 'Couldn’t load the app catalog.',
  catalogMoreFailed: 'Couldn’t load more apps. The list is incomplete.',
  catalogPartial: {
    one: '{{count}} app shown, not the whole catalog.',
    other: '{{count}} apps shown, not the whole catalog.',
  },
  catalogLoadingMore: {
    one: '{{count}} app shown, loading more…',
    other: '{{count}} apps shown, loading more…',
  },
  catalogComplete: {
    one: 'The catalog is fully loaded. Apps listed: {{count}}.',
    other: 'The catalog is fully loaded. Apps listed: {{count}}.',
  },
  catalogLoadMore: 'Load more',

  // An integration's details: what to know before connecting it
  factOwner: 'Whose connection',
  factAccess: 'Access and permissions',
  factSync: 'Sync',
  factHistory: 'History',
  factLimits: 'Limits',
  factDisconnect: 'If you disconnect',
  factCategories: 'Categories',
  ownerInbox:
    'The mail account you sign in with. It is added to your Rox account.',
  ownerInboxes: 'Your inboxes: {{accounts}}.',
  ownerSharedInboxes: 'Inboxes shared with you by their owners: {{accounts}}.',
  gmailAccess:
    'Rox asks Google for permission to read, send and organize mail, read contacts, and manage basic mail settings. Calendar access is a separate permission.',
  outlookAccess:
    'Rox asks Microsoft for permission to read, send and organize mail, change mailbox settings, and read contacts. Calendar access is a separate permission.',
  imapAccess:
    'Rox signs in to your mail server with the address and password you enter, to read and send mail. The password is stored encrypted.',
  mailSync:
    'New mail syncs on its own. Rox shows the state of the sync, but doesn’t report when it last ran.',
  mailHistory: 'Mail already in the inbox is loaded in the background.',
  mailDisconnect:
    'Inboxes are removed in Settings → Email. Removing your own inbox clears its mail data from Rox and can’t be undone. A shared inbox and its data stay with its owner.',
  githubOwner: 'The GitHub account you link to your Rox account.',
  githubOwnerNamed:
    'The GitHub account @{{username}}, linked to your Rox account.',
  githubAccess:
    'Pull requests and repositories. You choose the repositories on GitHub, when you install the Rox GitHub App.',
  githubSync:
    'Pull requests sync from the repositories where the Rox GitHub App is installed. Rox doesn’t report when it last ran.',
  githubDisconnect:
    'Rox stops syncing pull requests and repository access for agents until you reconnect.',
  granolaOwner: 'The Granola account whose key you enter.',
  granolaAccess:
    'Notes and transcripts the key can see. Needs an API key from a Granola Business or Enterprise plan.',
  granolaSync:
    'New meetings are imported as private calls after Granola finishes the summary. Rox doesn’t report when it last ran.',
  granolaHistory: 'Earlier meetings may not be imported.',
  granolaDisconnect:
    'New Granola meeting transcripts will stop importing into Rox. Existing calls remain.',
  retryNamed: 'Retry: {{name}}',
  appOwner:
    'The {{name}} account you sign in with, or whose key you enter. The connection belongs to your Rox account.',
  appAccess:
    'Agents act in {{name}} with the rights of that account. If {{name}} asks you to sign in, it shows the permissions before you agree. With an API key, agents get what the key allows.',
  appSync:
    'Nothing is synced in the background: agents call {{name}} when they need it.',
  appHistory:
    'Connecting copies nothing into Rox. Import, where it is offered, is a separate step in which you choose what to copy.',
  appDisconnect: 'Agents lose access to {{name}}.',
  serverOwner: 'You added this server to your Rox account.',
  serverAccess:
    'The server decides what its tools can do. Agents can call them, so keep only servers you trust.',
  serverSync:
    'Nothing is synced in the background: agents call the server when they need it.',
  serverDisconnect: 'The server leaves your list, and agents lose its tools.',
  roxMcpAccess:
    'The AI app works in your Rox workspace on your behalf, after you allow it.',
  localAgentsAccess:
    'Agents run on the computer you pair, with the coding tools installed there.',
  localAgentsSync: 'Each session is streamed into Rox while it runs.',

  // Importing Slack channels without their messages
  slackLoadingConnection: 'Loading Slack connection',
  slackLoadingChannels: 'Loading Slack channels',
  slackImportTitle: 'Import channels without history',
  slackImportDescription:
    'Copy public channel names and matching teammates into Rox. Messages stay in Slack; channels do not sync.',
  slackImportConnectHint:
    'Connect your Slack account to choose channels. No Slack admin role is needed, but your workspace may require app approval.',
  slackConnectFailed: 'Could not connect Slack. Please try again.',
  slackConnecting: 'Connecting Slack…',
  slackConnectToContinue: 'Connect Slack to continue',
  slackCardTitle: 'Import channels',
  slackCardDescription:
    'Recreate Slack channels in Rox with their name and the members who are on your team. Messages are not imported.',
  slackRefresh: 'Refresh',
  slackFindChannels: 'Find channels',
  slackProgressFailed: 'Could not load Slack import progress.',
  slackDiscoveryFailed: 'Slack channel discovery failed.',
  findSlackChannelsFailed: 'Failed to find Slack channels',
  importSlackChannelsFailed: 'Failed to import Slack channels',
  slackSearchChannels: 'Search channels',
  slackShowArchived: 'Show archived',
  slackSelectAllVisible: 'Select all visible',
  slackSelected: {
    one: '{{count}} selected. Filtering does not clear selections.',
    other: '{{count}} selected. Filtering does not clear selections.',
  },
  slackChannelsLabel: 'Slack channels',
  slackNoMatchingChannels: 'No matching channels.',
  slackNoPublicChannels: 'No public channels found',
  slackImportCount: {
    one: 'Import {{count}} channel',
    other: 'Import {{count}} channels',
  },
  slackPrivateNotImported:
    'Private channels and direct messages are not imported yet.',
  slackSelectChannel: 'Select {{name}}',
  slackArchived: 'Archived',
  slackImporting: 'Importing…',
  slackImported: 'Imported',
  slackImportedByTeammate: 'Imported by a teammate',
  slackOpenImported: 'Open imported channel {{name}}',
  slackCheckingMembers: 'Checking members…',
  slackMembersNotChecked: 'Members not checked yet',
  slackMembersOnTeam: {
    one: '{{count}} member on your team',
    other: '{{count}} members on your team',
  },
  slackMembersOfTotal: {
    one: 'On your team: {{count}} of {{total}}',
    other: 'On your team: {{count}} of {{total}}',
  },
  slackRunNone: 'Find public Slack channels to import.',
  slackRunRunning: 'Finding channels and checking members…',
  slackRunReady: 'Channels ready to import',
  slackRunFailed: 'Could not find channels',
  slackRunImporting: 'Importing channels…',
  slackRunCompleted: 'Import complete',

  // The integrations' own categories; the catalog's apps bring theirs in English
  categoryEmail: 'Email',
  categoryCalendar: 'Calendar',
  categoryCode: 'Code',
  categoryTasks: 'Tasks',
  categoryDocs: 'Docs',
  categoryChat: 'Chat',
  categoryMeetings: 'Meetings',
  categoryAgentTools: 'Agent tools',
  categoryAiApps: 'AI apps',
  categoryCustomMcp: 'Custom MCP',
  serverDescription:
    'An MCP server you added. Agents call its tools when you ask them to.',
  roxAi: 'Rox AI',
  aboutConnection: 'About this connection',
  whatsappOwner:
    'Your personal WhatsApp. The connection belongs to your Rox account, one WhatsApp at a time.',
  whatsappAccess:
    'Rox joins as a linked device, like WhatsApp Web, and doesn’t use WhatsApp’s business API. It keeps your chat list and contact names so you can choose. It keeps messages only from chats you add, and you send from your own number. WhatsApp can sign a linked device out.',
  whatsappSync:
    'New messages in the chats you add arrive while WhatsApp is connected. You can stop syncing one chat in its details. Disappearing and view-once messages from added chats stay in Rox.',
  whatsappHistory:
    'Earlier messages are copied only when you start an import in Rox: up to 500 messages or 90 days per chat. Your phone sends them, so WhatsApp must be open there.',
  whatsappDisconnect:
    'Rox stops receiving and sending. Chats already in Rox, their history and the access you gave to others stay.',
};
