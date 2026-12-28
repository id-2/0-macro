/** The Routines page: its header, card sections and empty state. */
export default {
  title: 'Routines',
  showLabel: 'Show routines',
  all: 'All',
  runs: 'Runs',
  runsHint: 'The latest run of each routine. Open one to see all of its runs.',
  runSeconds: '{{value}} s',
  runMinutes: '{{minutes}}m {{seconds}}s',
  runsEmpty: 'No runs yet. Once a routine runs, its result shows up here.',
  onOnly: 'On only',
  create: 'Create routine',
  search: 'Search routines',
  loadFailed: 'Could not load routines.',
  retry: 'Retry',
  yourRoutines: 'Your routines',
  activity: 'When something happens',
  schedule: 'On a schedule',
  listLabel: 'Routines',
  loading: 'Loading routines',
  unavailable: 'Routines are unavailable',
  noMatches: 'No matching routines',
  noEnabledRoutines: 'No routines are on',
  allSwitchedOff:
    'Every routine you created is off: {{total}}. None of them starts by itself.',
  showAll: 'Show all',
  emptyTitle: 'No routines yet',
  emptyBody:
    'The routines you create show up here, on or off. Start with one above, or describe your own.',
  emptyBodyNoSuggestions:
    'The routines you create show up here, on or off. Describe your own to start.',
  newRoutine: 'New routine',
  browseDiscover: 'Browse Discover',
  startWithOne: 'Start with one of these',
  enabledFor: 'Enabled for {{name}}',
  moreFor: 'More for {{name}}',
  on: 'On',
  off: 'Off',
  notRunYet: 'Not run yet',
  ran: 'Last run {{at}}',
  failedAt: 'Failed {{at}}',
  stoppedAt: 'Stopped {{at}}',
  skippedAt: 'Skipped {{at}}',
  runningNow: 'Running now',
  stop: 'Stop',
  stopName: 'Stop the run of {{name}}',
  stopping: 'Stopping…',
  stopFailed: 'Couldn’t stop the run',
  saving: 'Saving…',
  turnOn: 'Turn on',
  turnOff: 'Turn off',
  updateScheduleFirst: 'Update the schedule before turning this routine on',
  waitForRun:
    'Wait for the current run to finish before turning this routine on',
  turnedOff: '{{name}} is off',
  turnedOffHint: 'Its settings and past runs are kept',
  // Why a bot's routine that is on doesn't run, shown on its page.
  blocked: 'Not running right now',
  blocked_bot_paused:
    'Its bot is paused. It runs again once you resume the bot.',
  blocked_failures:
    'It failed three times in a row. Check its history, then resume it.',
  blocked_daily_limit:
    'Your bots reached their daily limit. It runs again when the limit resets.',
  blocked_bot_cap:
    'Its bot reached its own daily limit. It runs again when the limit resets.',
  blocked_missing_connection:
    'An app it needs isn’t connected. Connect the app to run it.',
  blocked_awaiting_dry_run: 'It waits for a trial run that you approve.',
  resume: 'Resume',
  // Trying a bot's routine out on its page before turning it on.
  dryRun: 'Trial run',
  dryRunStart: 'Try it out',
  dryRunAgain: 'Try again',
  dryRunOpen: 'Open the run',
  dryRunFirst: 'Try it out before turning it on',
  dryRunNotStarted: 'Couldn’t start the trial run',
  sponsorshipTermsChanged:
    'This routine changed. Check what it does now, then confirm again.',
  dryRun_required:
    'See what this routine does before you turn it on. It does all of its work, and nothing is sent.',
  dryRun_hint:
    'See what this routine does now. It does all of its work, and nothing is sent.',
  dryRun_running: 'Working. Nothing is sent.',
  dryRun_failed: 'The trial didn’t finish. Open the run to see why.',
  dryRun_outdated:
    'The routine changed since its last trial. Try it out again.',
  dryRun_agents:
    'An agent tried this out. Run your own trial to turn the routine on.',
  dryRun_ready:
    'Nothing was sent. Once you turn the routine on, it does this without asking you.',
  // The same for a routine that is already on.
  dryRunOn_required:
    'This routine is on, but it doesn’t run until you try it out. The trial does all of its work, and nothing is sent.',
  dryRunOn_agents:
    'An agent tried this out. Run your own trial to let the routine do this without asking you.',
  dryRunOn_ready:
    'Nothing was sent. From now on the routine does this without asking you.',
  draftAsked: 'It will ask you about this every time.',
  // A routine that mixes a bot with code or other agents.
  dryRunNone: 'No trial run for this routine',
  dryRunNoneWhy:
    'It has other steps beside those of {{bot}}, and only a routine made of one bot’s steps can be tried out. So {{bot}} asks you every time before an action it doesn’t take on its own. The run waits for your answer for up to 24 hours: once you answer, {{bot}} finishes and the steps after it run; without an answer, the run ends there. To try the routine out, leave only the steps of {{bot}}.',
  dryRunNoDrafts: 'It would send and change nothing outside your workspace.',
  drafts: 'What it would do',
  draftDetails: 'Show everything it would send',
  // What a bot's routine costs and does, on its page.
  about: 'What to expect',
  cost: 'Cost of one run',
  costEstimate: 'Estimate',
  costLoading: 'Reading what its runs cost',
  costFailed: 'Couldn’t read what its runs cost.',
  costUsual: 'Usually about {{amount}}',
  costRange: {
    one: 'From {{lowest}} to {{highest}}, by its last run',
    other: 'From {{lowest}} to {{highest}}, by its last {{count}} runs',
  },
  costGuess: {
    one: 'Going by {{count}} other automation of yours',
    other: 'Going by {{count}} other automations of yours',
  },
  costAtMost: 'No more than {{amount}}',
  costUnknown:
    'It hasn’t run yet. Its usual cost shows here after the first run.',
  actions: 'What it does outside your workspace',
  actionsUnknown:
    'Try it out to see which actions it takes and whom it reaches.',
  actionsNone: 'Nothing',
  actionsAsked: 'Something else, which it asks you about each time',
  frequency: 'How often it can run',
  frequency_one: { other: 'One run at a time.' },
  frequency_events: {
    one: 'Events that come during a run wait for the next one, which takes them together. {{count}} can wait; more are dropped.',
    other:
      'Events that come during a run wait for the next one, which takes them together. Up to {{count}} can wait; more are dropped.',
  },
  frequency_failures: {
    one: 'It stops after {{count}} failed run, until you resume it.',
    other:
      'It stops after {{count}} failed runs in a row, until you resume it.',
  },
  quiet: 'Quiet mode',
  quietDescription:
    'Don’t notify me about runs that went well. Failures always notify.',
  quietFailed: 'Couldn’t change quiet mode',
};
