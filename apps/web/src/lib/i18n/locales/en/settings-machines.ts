export default {
  title: 'Machines',
  description: 'Providers and machines your agents can run on.',
  backToAgents: 'Agents',
  newMachine: 'New machine',
  builtInMachines: 'Built-in machines',
  builtIn: 'Built in',
  roxDescription:
    'Rox in house fast and powerful agent. Uses official Rox tools and MCPs to get the job done.',
  connected: 'Connected',
  offline: 'Offline',
  rename: 'Rename',
  remove: 'Remove',
  machinesLoadFailed: 'Could not load your machines. Try refreshing this page.',
  lastConnected: 'Last connected {{date}}',
  neverConnected: 'Never connected',
  removeFailed: 'Failed to remove machine',
  renameFailed: 'Failed to rename machine',
  renameTitle: 'Rename machine',
  name: 'Name',
  cancel: 'Cancel',
  save: 'Save',
  saving: 'Saving…',
  removeTitle: 'Remove {{name}}?',
  removeDescription:
    "Agents using this machine will stop running until it's reconnected. roxd on it will need to pair again.",
  removeMachine: 'Remove machine',
  removing: 'Removing…',
  cursorDescription:
    'Bring your own Cursor subscription to Rox. Manage Cursor Cloud sessions directly in the app.',
  cursorConnected: 'Cursor connected',
  cursorSaveFailed: 'Failed to save your Cursor API key',
  cursorDisconnectFailed: 'Failed to disconnect Cursor',
  cursorKeyFormat: 'Cursor API keys start with {{prefixes}}',
  cursorDisconnectTitle: 'Disconnect Cursor?',
  cursorDisconnectBody:
    "Remove your Cursor connection from Rox? This removes Rox's copy of the API key but does not revoke it in Cursor.",
  disconnect: 'Disconnect',
  cursorLoading: 'Loading Cursor connection',
  cursorLoadFailed:
    'Could not load your Cursor connection. Try refreshing this page.',
  apiKey: 'API key',
  cursorKeyHelp:
    'Create an API key in Cursor and paste it here. Rox stores it encrypted.',
  defaultModel: 'Default model',
  cursorModelHelp:
    'The model new `@cursor` sessions start on. Recommended models stay up top; everything else is behind More models.',
  cursorDisconnectHelp:
    "Disconnecting removes Rox's copy of the key but does not revoke it in Cursor.",
  connectCursor: 'Connect Cursor',
  connecting: 'Connecting…',
  connectCursorDescription:
    'Run agents on your own Cursor subscription. Sessions run in Cursor Cloud and stream into Rox.',
  back: 'Back',
  cursorSteps: 'Cursor setup steps',
  cursorCreateKey: 'Create an API key in Cursor',
  cursorCreateKeyHelp:
    'In the Cursor dashboard, open “API & SSH Keys” and click “New API Key”.',
  cursorKeysImage:
    'Cursor dashboard with API & SSH Keys selected and the New API Key button',
  cursorOpenKeys: 'Open API & SSH Keys',
  cursorPasteKey: 'Paste your API key',
  cursorKeyUse:
    'Rox stores it encrypted and only uses it to start and follow your Cursor sessions.',
  cursorKeyRemovable: 'You can remove the key at any time from this page.',
  cursorKeySaved: 'Key saved {{date}}',
  cursorChooseModel: 'Choose default model',
  cursorChooseModelHelp:
    'New Cursor agents start with this model. You can change it per agent.',
  cursorModelLocked: 'Available once Cursor is connected',
  cursorModelFallback: 'Used when an agent doesn’t pick its own.',
  done: 'Done',
  close: 'Close',
  pairingInvalid: 'This pairing code is invalid, expired, or already claimed.',
  lookupFailed:
    "We couldn't check this code. Check the code and your connection, then try again.",
  approveFailed: "We couldn't connect this machine. Try again.",
  machineConnected: 'Machine connected',
  pairingDescription: 'Connect an agent running on your own machine.',
  pairingFinishing:
    'Machine connected. roxd will finish pairing automatically.',
  tryAnotherCode: 'Try another code',
  confirmCode: 'Confirm this matches the code roxd printed.',
  approveAccount:
    "The computer will be connected to {{account}}. Approve only a code you got from RoxD yourself: whoever sent you someone else's code could read what your agents do.",
  requestedName: 'Requested name:',
  host: 'Host:',
  expiresIn: {
    one: 'Expires in {{count}} minute',
    other: 'Expires in {{count}} minutes',
  },
  share: 'Share',
  sharePrivate: 'Private',
  sharePrivateDescription: 'Only you can run agents on this machine.',
  shareTeam: 'Team',
  shareTeamDescription: 'Your team can run agents on this machine.',
  shareTeamUnavailable: 'Create or join a team before sharing machines.',
  allowBypass: 'Allow bypassing permission requests',
  bypassOff:
    'When off, every agent on this machine must ask for permission. You can change this later in Machines.',
  bypassWarning:
    'Agents can run commands and edit files on this machine without approval. Only enable this if you trust everyone who can create agents on this machine.',
  lookingUp: 'Looking up pairing code',
  pairingCode: 'Pairing code',
  newCodeHelp: 'Already configured? Press P in roxd to get a new code.',
  approve: 'Approve',
  approving: 'Approving…',
  lookUp: 'Look up',
  setupSteps: 'Machine setup steps',
  installRoxd: 'Install roxd',
  installSoon:
    'roxd has no public release yet. The install command will appear here.',
  alreadyRunsRoxd: 'Already running roxd?',
  installUnix: 'On macOS or Linux, run in a terminal:',
  installWindows: 'On Windows, run in PowerShell:',
  updateRoxd: 'Run it again later to update roxd.',
  runRoxd: 'Run roxd',
  runRoxdHelp:
    'Open a terminal in the folder where roxd should keep its configuration and run:',
  quickstartHelp:
    'Choose your agent, workspace, and access in Quickstart, then select “Create and pair”. Keep roxd running.',
  enterCode: 'Enter your pairing code',
  enterCodeHelp:
    'Enter the device code from your terminal to review and connect this machine.',
};
