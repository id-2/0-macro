export default {
  mailTitle: 'Mail',
  mailHint:
    'The latest mail in your inbox, letters that wait for your reply and a short brief. It can prepare a draft for you, and only you send it.',
  sessionsTitle: 'Agent results',
  sessionsHint:
    'What agents reported when they finished or stopped to ask you, and the next steps they propose. OK sends the agent on with those steps, Change sends it on with your comment.',

  settingsNamed: 'Settings: {{title}}',
  settingsShow: 'What to show',
  settingsRows: 'Rows in each list',
  settingsRowsFewer: 'Fewer rows',
  settingsRowsMore: 'More rows',
  settingsFailed: 'The setting was not saved. Try again.',
  settingsUnavailable:
    'Your settings could not be read, so the standard ones are shown.',
  showIncoming: 'Latest mail',
  showNeedsReply: 'Waiting for your reply',
  showBrief: 'Brief',
  showDrafts: 'Draft button',
  showWaiting: 'Waiting for you',
  showFinished: 'Finished',
  showNextSteps: 'Next steps and answers',
  askAgent: 'Set up with an agent',
  askAgentHelp: 'The agent looks at your settings and suggests what to change.',
  askAgentPrompt:
    'Help me set up the "{{title}}" widget on Home. Look at its current settings and at how I use it, suggest what to change and why, and change nothing until I agree.',
  askAgentFailed: 'The chat with the agent did not open. Try again.',

  trackingTitle: 'What Rox remembers for suggestions',
  trackingPlaces:
    'Always: which widgets are on Home, their order and whether they had data.',
  trackingActions: 'How often I use the buttons',
  trackingWorkspace: 'Open sections and connected apps',
  trackingHelp:
    'Only names and counts, never letters, titles or messages. Turning a switch off deletes what it collected.',

  nothingChosen: 'Every part of this widget is turned off.',

  incoming: 'Latest mail',
  incomingEmpty: 'The inbox is empty.',
  needsReply: 'Waiting for your reply',
  needsReplyEmpty: 'Nobody is waiting for your reply.',
  needsReplyMore: '{{shown}} of {{total}}',
  brief: 'Brief',
  briefWindow: 'Last 30 days',
  briefNeedsReply: {
    one: '{{count}} letter to answer',
    other: '{{count}} letters to answer',
  },
  briefAwaiting: {
    one: '{{count}} letter of yours without an answer',
    other: '{{count}} letters of yours without an answer',
  },
  briefDue: {
    one: '{{count}} letter due today or earlier',
    other: '{{count}} letters due today or earlier',
  },
  focusOff:
    'Mail sorting is not available to this account, so letters to answer and the brief cannot be shown.',
  unread: 'Unread',
  dueOn: 'Due {{date}}',
  notConnected: 'No mailbox is connected.',
  connectMail: 'Connect mail',
  expired: 'The mailbox needs to be connected again.',
  reconnectMail: 'Connect again',
  noMailAccess: 'You have no access to mail in this account.',

  draft: 'Draft a reply',
  draftNamed: 'Draft a reply: {{subject}}',
  draftWriting: 'Writing a draft',
  draftReady: 'Draft is ready. Nothing was sent.',
  draftExists: 'This letter already has a draft.',
  draftSkipped: 'This letter needs no reply, so no draft was made.',
  draftFailed: 'The draft was not made.',
  draftOffline: 'You are offline, so a draft cannot be made.',
  draftOpen: 'Open draft',

  sessionsEmpty: 'No results are waiting for you.',
  sessionWaiting: 'Waits for you',
  sessionFinished: 'Finished',
  sessionFailed: 'Failed',
  sessionStopped: 'Stopped',
  sessionWorking: 'At work',
  sessionNoAccess: 'You have no access to this session.',
  sessionLoadFailed: 'The result could not be read.',
  noSummary: 'The agent left no summary.',
  nextSteps: 'Next steps',
  tooManySteps:
    'The agent proposed more steps than fit here. Open the session to read them all.',
  asksInSession:
    'The agent asks for a permission or an answer. Open the session to decide.',
  readOnly: 'You can read this session but not answer in it.',
  approve: 'OK',
  approveNamed: 'OK, go on with these steps: {{name}}',
  change: 'Change',
  changeNamed: 'Change the next steps: {{name}}',
  comment: 'Comment',
  commentNamed: 'Write to the agent: {{name}}',
  commentLabel: 'What to change or do',
  commentPlaceholder: 'For example: skip step 2 and show me the table first',
  commentSend: 'Send to agent',
  commentCancel: 'Cancel',
  openSession: 'Open session',
  answerSending: 'Sending',
  answerSent: 'Sent. The agent is going on.',
  answerFailed: 'Not sent. Try again.',
  answerMovedOn:
    'Not sent: the session has changed since. Check the new result.',
  approvePrompt: 'I agree. Go on with these next steps:\n\n{{steps}}',
  changePrompt:
    'Go on with the next steps, but with this change:\n\n{{comment}}\n\nThe steps you proposed:\n\n{{steps}}',

  toolRead: 'Read Home widget settings',
  toolConfigure: 'Set up Home widgets',
  toolOnHome: 'On Home',
  toolOff: 'Not on Home',
};
