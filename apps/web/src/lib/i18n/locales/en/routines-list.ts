/** The Routines page: its header, card sections and empty state. */
export default {
  title: 'Routines',
  showLabel: 'Show routines',
  all: 'All',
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
  emptyTitle: 'Nothing is running yet',
  emptyBody:
    'Routines you turn on show up here with their last run. Turn on one above, or describe your own.',
  emptyBodyNoSuggestions:
    'Routines you turn on show up here with their last run. Describe your own to start.',
  newRoutine: 'New routine',
  browseDiscover: 'Browse Discover',
  startWithOne: 'Start with one of these',
  enabledFor: 'Enabled for {{name}}',
  moreFor: 'More for {{name}}',
  off: 'Off',
  notRunYet: 'Not run yet',
  ran: 'Ran {{at}}',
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
  blocked_needs_login: 'Its bot needs you to sign in to a site again.',
  blocked_plan_limit: 'Your plan doesn’t allow more active routines.',
  blocked_awaiting_dry_run: 'It waits for a trial run that you approve.',
  resume: 'Resume',
};
