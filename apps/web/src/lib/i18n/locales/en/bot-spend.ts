export default {
  tab: 'Spend',
  loading: 'Loading spend',
  today: 'Today',
  todayDescription:
    'What automations spend. Talking to the bot counts toward your chat limit instead.',
  thisBot: 'This bot',
  allBots: 'All your bots',
  noCap: 'no cap of its own',
  ofLimit: '{{spent}} of {{limit}}',
  left: '{{amount}} left',
  resets: 'Starts again on {{when}}',
  meterWarning: 'At 80% ordinary automations stop.',

  state_warned: 'At least 80% of the daily limit is used',
  state_warnedDescription:
    'Ordinary automations wait until the limit starts again on {{when}}. Important ones go on.',
  state_exhausted: 'The daily limit is used up',
  state_exhaustedDescription:
    'Every automation of your bots waits until the limit starts again on {{when}}. Bots still answer in chat.',
  state_over: 'More is spent than the limit allows',
  state_overDescription:
    'The limit is {{limit}} now, and {{spent}} is already spent. It was lowered today, or the last run went a little over. Automations wait until {{when}}.',
  state_capReached: 'This bot has spent its daily cap',
  state_capReachedDescription:
    'Its automations wait until {{when}}, or until you raise the cap. Your other bots go on.',
  whoRaises:
    'The size of the limit is set by whoever runs Rox for you or by your team’s admins, not here.',
  stopped: 'What stopped',

  automations: 'By automation',
  automationsLoading: 'Loading spend by automation',
  period: 'Period',
  period_1: 'Today',
  period_7: '7 days',
  period_30: '30 days',
  total: 'Total',
  empty: 'Nothing spent yet',
  emptyDescription:
    'What each automation costs shows here after its first run.',
  noAutomations: 'This bot has no automations.',
  deleted: 'Deleted automation',
  runs: { one: '{{count}} run', other: '{{count}} runs' },
  noRuns: 'No runs',
  calls: 'AI calls',
  inputTokens: 'Tokens read',
  outputTokens: 'Tokens written',
  cacheReadTokens: 'Read from cache',
  cacheWriteTokens: 'Saved to cache',
  priority: 'Priority',
  priorityFor: 'Priority: {{name}}',
  priority_normal: 'Normal',
  priority_important: 'Important',
  priority_normalDescription: 'Stops at 80% of the daily limit.',
  priority_importantDescription: 'Runs until the daily limit is used up.',

  caps: 'Caps',
  capsDescription:
    'How much this bot may spend on its own. A change works from the next run.',
  dailyCap: 'A day, $',
  dailyCapHint: 'Leave empty for no cap besides the shared limit.',
  runCap: 'One run, $',
  runCapHint: 'Leave empty for the usual {{amount}}.',
  capInvalid: 'Enter an amount in dollars, such as 10 or 2.50.',
  runCapZero: 'One run needs more than $0.',

  accountRow: 'Bots',
  accountRowDescription:
    'What your bots spent on their own today. Starts again on {{when}}.',
  accountSpent: '{{spent}} of {{limit}}',
  accountLeft: '{{amount}} left',
  accountLoading: 'Loading the limit for bots',
  accountFailed: "Couldn't load the limit for bots.",
};
