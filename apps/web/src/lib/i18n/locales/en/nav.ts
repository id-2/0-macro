export default {
  roxIdle: 'Ready',
  roxListening: 'Listening',
  roxQueued: 'Queued',
  roxThinking: 'Analyzing',
  roxPlanning: 'Planning',
  roxSearching: 'Searching',
  roxReading: 'Reading',
  roxMemory: 'Recalling',
  roxComputing: 'Computing',
  roxWriting: 'Writing an answer',
  roxDelegating: 'Delegating',
  roxParallel: 'Working in parallel',
  roxTool: 'Using a tool',
  roxSyncing: 'Syncing',
  roxVerifying: 'Verifying',
  roxApproval: 'Approval needed',
  roxPaused: 'Paused',
  roxDone: 'Done',
  roxError: 'Failed',
  roxCancelled: 'Canceled',
  roxNav: '{{action}} · {{stage}}',
  roxCounts:
    '{{stage}} · Working {{active}} · Awaiting approval {{approvals}} · Errors {{errors}} · Queued {{queued}}',

  // Destinations
  roxHome: 'Rox home',
  account: 'Account',
  // Rail captions, about 70px wide. Each starts the full name above or below.
  kbShort: 'Knowledge',
  reviewsShort: 'Reviews',
  schedulingShort: 'Scheduling',
  home: 'Home',
  kb: 'Knowledge Base',
  notifications: 'Notifications',
  search: 'Search',
  drive: 'Drive',
  files: 'Files',
  documents: 'Documents',
  email: 'Email',
  chat: 'Chat',
  channels: 'Channels',
  tasks: 'Tasks',
  calendar: 'Calendar',
  agents: 'Agents',
  skills: 'Skills',
  customers: 'Customers',
  contacts: 'Contacts',
  calls: 'Calls',
  reviews: 'Reviews',
  scheduling: 'Scheduling',
  external: 'External',
  activity: 'Activity',
  forYou: 'For you',
  recent: 'Recent',
  settings: 'Settings',

  // A view's own navigation: the sidebar toggle, and back to the list
  showSidebar: 'Show sidebar',
  hideSidebar: 'Hide sidebar',
  showNavigation: 'Show navigation',
  hideNavigation: 'Hide navigation',
  sidebar: 'Sidebar',
  backToList: 'Back',

  // Go-to shortcuts
  goTo: 'Go to {{label}}',
  goToPage: 'Go to page',
  sendInvites: 'Send Invites',

  // Open-in-split menu
  openInNewSplit: 'Open in new split',
  openInNewTab: 'Open in new tab',
  openFullscreen: 'Open fullscreen',
  openInCurrentSplit: 'Open in current split',
  contentAlreadyOpen: 'Content already open',

  // Rail buttons
  hideFromSidebar: 'Hide from sidebar',
  unreadItems: 'Unread items',
  unreadNotifications: {
    one: '{{count}} unread notification',
    other: '{{count}} unread notifications',
  },
  manyUnreadNotifications: {
    other: 'More than {{count}} unread notifications',
  },
  activeCall: 'Active call',
  returnToCall: 'Return to call',
  nextMeeting: 'Next meeting: {{time}}',
  more: 'More',
  moreOptions: 'More options',
  create: 'Create',
  downloads: 'Downloads',
  fileTransfers: 'File transfers',
  transferCounts: 'Uploading {{uploads}} · Downloading {{downloads}}',
  uploadProgress: 'Upload progress {{percent}}',
  transfersIdle: 'No transfers in progress',
  transfersComplete: 'Transfers completed',
  transfersFailed: 'A file transfer failed',
  help: 'Help',
  helpMessage: 'Message support',
  helpCall: 'Book a call',
  helpEmail: 'Email {{email}}',
  signedInAs: 'Signed in as {{name}}',

  // Customize sidebar
  customizeSidebar: 'Customize sidebar',
  customizeSidebarDescription:
    'Choose which apps appear in the sidebar and drag to reorder them. Rox opens to the top app.',
  moveItemUp: 'Move {{label}} up',
  moveItemDown: 'Move {{label}} down',
  dragToReorder: 'Drag to reorder',
  reorderItem: 'Reorder {{label}}',

  // App update
  updateAvailable: 'Update available',
  updateNewVersionTitle: 'New version available',
  updateWebDescription:
    'A new version of Rox is ready. Reload the page to use it.',
  updateWebFailedLoadDescription:
    "Part of Rox couldn't load because a new version is out. Reload the page to use it.",
  updateReload: 'Reload',
  updateApplied: 'Page reloaded to start latest version of Rox.',
  updateDesktopReadyTitle: 'Desktop app update ready',
  updateNativeDescription:
    'Restart Rox to install it, or keep working and it installs when you quit.',
  updateRestartAndUpdate: 'Restart and update',
  updateNativePreparingDescription:
    'Saving your work before Rox restarts to install the update.',
  updatePreparingRestart: 'Preparing to restart…',
  updateDesktopFailedTitle: "Couldn't install the desktop app update",
  updateNativeFailedDownloadingDescription:
    'Rox is still on the version you had. The update is downloading again so you can try again.',
  updateNativeFailedDescription:
    'Rox is still on the version you had. Restart Rox to try installing the update again.',
  updateDownloading: 'Downloading…',
  updateTryAgain: 'Try again',
};
