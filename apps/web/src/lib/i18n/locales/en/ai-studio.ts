/** AI studio settings: coding sessions, where agents run, default repository. */
export default {
  codingTitle: 'Coding sessions',
  codingDescription:
    'What every new coding session starts with. Sessions already running keep the settings they started with.',
  loadingSetting: 'Loading setting',
  settingLoadFailed: 'Could not load this setting',
  retry: 'Retry',
  createTasks: 'Create tasks',
  createTasksAbout:
    'Whether the agent looks for similar work and creates a Rox task before it changes code.',
  createTasksOn:
    'On: before changing code, the agent looks for related work and links the session to a Rox task, creating one when none fits.',
  createTasksOff:
    'Off: sessions start without a task. You can still ask for one in the prompt.',
  openPullRequests: 'Open pull requests',
  openPullRequestsAbout:
    'Whether the agent hands its work over as a pull request.',
  openPullRequestsOn:
    'On: the agent delivers its work as a pull request and links it to the session.',
  openPullRequestsOff:
    'Off: the agent is not told to open a pull request. You can still ask for one in the prompt.',
  updateFailed: 'Could not update coding preferences',
  repository: 'Default repository',
  repositoryAuto: 'Auto-detect',
  repositoryAutoDescription:
    'Not set: Rox picks a repository from your prompt and recent work. This setting is kept on this device only.',
  repositorySetDescription:
    'Set by you: new coding conversations on this device start with this repository. You can switch it in the composer.',
  repositoryUnavailable: '{{name}} (unavailable)',
  repositoryUnavailableDescription:
    'This repository is no longer accessible. New conversations will use auto-detect until you choose another repository or restore access.',
  repositoriesLoading: 'Loading repositories',
  repositoriesFailed: 'Could not load GitHub repositories.',
  repositoriesNone: 'No repositories yet. Connect GitHub to choose one here.',
  connectGithub: 'Connect GitHub',
  setupLabel: 'Agent setup',
  setupLoading: 'Loading agent setup',
  cursorConnectTitle: 'Connect Cursor',
  cursorConnectDescription:
    'Use your Cursor subscription to run agents in Rox.',
  cursorConnectedDescription: 'Runs on your Cursor plan.',
  connect: 'Connect',
  connectCursor: 'Connect Cursor',
  connected: 'Connected',
  manage: 'Manage',
  manageCursor: 'Manage Cursor',
  ownAgentTitle: 'Bring your own agent',
  ownAgentDescription:
    'Pair Claude Code, Codex, or another agent on your computer with roxd.',
  setUp: 'Set up',
  setUpOwnAgent: 'Set up your own agent',
  paired: 'Paired',
  managePaired: 'Manage paired machines',
  modelsConnect: 'Connect the machine to load models.',
  modelsUnsupported: 'This machine does not provide model discovery.',
  modelsFailed: 'Could not load models from this machine.',
  modelsLoading: 'Loading models…',
  modelsNone: 'This machine returned no models.',
  attachImagesUnsupported:
    'Image attachments are not supported in agent sessions yet.',
  attachUnsupported: 'Could not attach this item to the agent session.',
  attachFailed: 'Could not load an attachment. Please try again.',
  model: 'Model',
  loadingComposer: 'Loading agent composer',
  loadingRoutines: 'Loading routines',
  loadingConnections: 'Loading connections',
  loadingAgents: 'Loading agents',
  agents: 'Agents',
  create: 'New',
};
