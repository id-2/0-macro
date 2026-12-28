/**
 * What notifications say: who did what, where. A verb follows its actor's name
 * ("Sam replied"), and one that ends in a preposition is followed by its place
 * ("Sam replied in #launch"), so every translation keeps that order.
 */
export default {
  someone: 'Someone',
  roxAgent: 'Rox agent',

  // Lists of people
  listTwo: '{{first}} and {{second}}',
  listThree: '{{first}}, {{second}} and {{third}}',
  listMore: {
    one: '{{first}}, {{second}} and {{count}} other',
    other: '{{first}}, {{second}} and {{count}} others',
  },
  inPlace: '{{text}} in {{place}}',

  // What someone did, on its own
  mentionedYou: 'mentioned you',
  replied: 'replied',
  reacted: 'reacted',
  reactedToYourMessage: 'reacted to your message',
  sentYouMessage: 'sent you a message',
  sentMessage: 'sent a message',
  commented: 'commented',
  stackCommented: {
    one: '{{names}} commented',
    other: '{{names}} commented',
  },
  invitedYou: 'invited you',
  startedConversation: 'started a conversation',
  sentYouEmail: 'sent you an email',
  respondedToThread: 'responded to thread',
  askedToJoin: 'asked to join',
  responded: 'responded',
  updated: 'updated',
  wantsReview: 'wants your review',
  reviewed: 'reviewed',
  changed: 'changed',
  joined: 'joined',
  needsReconnection: 'needs reconnection',
  notified: 'notified you about',

  // What someone did, followed by where
  mentionedYouIn: 'mentioned you in',
  mentionedInCommentOn: 'mentioned you in a comment on',
  repliedToCommentOn: 'replied to a comment on',
  commentedOn: 'commented on',
  sentMessageIn: 'sent a message in',
  reactedIn: 'reacted to your message in',
  repliedIn: 'replied in',
  invitedYouTo: 'invited you to',
  requestedToUse: 'requested to use',
  requestedAccessTo: 'requested access to',
  requestedViewAccess: 'requested view access',
  requestedCommentAccess: 'requested comment access',
  requestedEditAccess: 'requested edit access',
  requestedViewAccessTo: 'requested view access to',
  requestedCommentAccessTo: 'requested comment access to',
  requestedEditAccessTo: 'requested edit access to',
  grantedViewAccess: 'granted you view access',
  grantedCommentAccess: 'granted you comment access',
  grantedEditAccess: 'granted you edit access',
  grantedViewAccessTo: 'granted you view access to',
  grantedCommentAccessTo: 'granted you comment access to',
  grantedEditAccessTo: 'granted you edit access to',
  removedAccessTo: 'removed your access to',
  reviewRequestedOn: 'requested your review on',
  failedCheckOn: 'failed a check on',
  completedCheckOn: 'completed a check on',
  providerMessageIn: 'New {{provider}} message in',

  // Other events
  sentTask: 'sent a task',
  sentDocument: 'sent a document',
  sentNewEmail: 'sent a new email',
  startedCall: 'started a call',
  assignedYouTask: 'assigned you a task',
  updatedPullRequest: 'updated a pull request',
  reminder: 'Reminder',
  upcomingEvent: 'Upcoming event',
  aiResponded: 'AI responded',
  roxResponded: 'Rox responded',
  emailSharingChanged: 'Your CRM email sharing changed',
  pingedYou: '{{sender}} pinged you',
  pingedYourself: 'You pinged yourself',
  providerMessage: 'New {{provider}} message',

  // How an agent's run ended. The session itself is ready for another message
  // after each of them, which its status says separately.
  runFinished: 'finished',
  runFinishedIn: 'finished',
  runFailed: 'stopped with an error',
  runFailedIn: 'stopped with an error in',
  runCancelled: 'was stopped',
  runCancelledIn: 'was stopped in',
  runLimited: 'stopped at its limit',
  runLimitedIn: 'stopped at its limit in',
  runRefused: 'declined the request',
  runRefusedIn: 'declined the request in',
  needsAnswer: 'needs your answer',
  needsAnswerIn: 'needs your answer in',
  runFailedHint: 'Open the session to see the error and continue.',

  // Previews
  attachmentOnly: 'Sent an attachment',
  reactedTo: 'Reacted {{emoji}} to: {{text}}',
  reactedToMessage: 'Reacted {{emoji}} to your message',
  untitledEvent: '(No title)',
  allDay: 'All day',

  // Routines, computers and agent sign-ins
  routineFailed: 'failed',
  routineFinished: 'finished',
  routineRunFinished: 'Its run finished.',
  routineRunFailed: 'Its run failed.',
  routineNeedsApps: {
    one: 'It needs {{apps}} connected to run. Reconnect it.',
    other: 'It needs {{apps}} connected to run. Reconnect them.',
  },
  agentsStoppedOn: 'Agents on {{runtime}} have stopped.',
  agentStopped: '{{first}} has stopped.',
  agentsStoppedTwo: '{{first}} and {{second}} have stopped.',
  agentsStoppedMore: {
    one: '{{first}} and {{count}} other have stopped.',
    other: '{{first}} and {{count}} others have stopped.',
  },
  signInExpiresSoon: '{{agent}} sign-in expires soon',
  signInExpiresToday: '{{agent}} sign-in expires today',
  signInExpired: '{{agent}} sign-in expired',
  signInExpiresSoonBody:
    'Its {{agent}} sign-in expires soon. Sign in again in Settings → Machines.',
  signInExpiresTodayBody:
    'Its {{agent}} sign-in expires today. Sign in again in Settings → Machines.',
  signInExpiredBody:
    'Its {{agent}} sign-in expired. Sign in again in Settings → Machines.',
  isReady: 'is ready',
  agentSetupFailed: "couldn't be set up",
  computerSetupFailed: 'could not be set up',
  computerReadyBody:
    'Connect your AI and finish setup, then create an agent on it.',
  computerFailedBody: '{{reason}} Retry from the setup flow.',

  // One line for a notification on the row it is about
  sharedWithYou: 'shared with you',
  mentionedInComment: 'mentioned you in a comment',
  repliedToComment: 'replied to a comment',
  requestedAccess: 'requested access',
  grantedAccess: 'granted access',
  removedAccess: 'removed access',
  sentEmail: 'sent an email',
  assignedYou: 'assigned you',
  completedCheck: 'completed a check',
  requestedReview: 'requested your review',
  commentedOnPullRequest: 'commented on a pull request',
  mentionedOnPullRequest: 'mentioned you on a pull request',
  reviewedPullRequest: 'reviewed your pull request',
  reminderVerb: 'reminder',
  upcomingEventVerb: 'upcoming event',
  routineRan: 'ran',
  needsSignIn: 'needs a new sign-in',
  finishedSetup: 'finished setup',
  pinged: 'pinged you',

  // Several notifications on one row: "Sam: 3 replies"
  stackFromOne: '{{sender}}: {{things}}',
  stackFrom: '{{things}} from {{names}}',
  stackBy: '{{things}} by {{names}}',
  namesAndMore: {
    one: '{{first}} and {{count}} other',
    other: '{{first}} and {{count}} others',
  },
  countReplies: { one: '{{count}} reply', other: '{{count}} replies' },
  countMessages: { one: '{{count}} message', other: '{{count}} messages' },
  countReactions: { one: '{{count}} reaction', other: '{{count}} reactions' },
  countResponses: { one: '{{count}} response', other: '{{count}} responses' },
  countMentions: { one: '{{count}} mention', other: '{{count}} mentions' },
  countDocuments: {
    one: '{{count}} document shared',
    other: '{{count}} documents shared',
  },
  countComments: { one: '{{count}} comment', other: '{{count}} comments' },
  countAccessRequests: {
    one: '{{count}} access request',
    other: '{{count}} access requests',
  },
  countAccessGrants: {
    one: '{{count}} access grant',
    other: '{{count}} access grants',
  },
  countAccessRemovals: {
    one: '{{count}} access removal',
    other: '{{count}} access removals',
  },
  countEmails: { one: '{{count}} email', other: '{{count}} emails' },
  countInvites: { one: '{{count}} invite', other: '{{count}} invites' },
  countJoinRequests: {
    one: '{{count}} request to join',
    other: '{{count}} requests to join',
  },
  countTasks: { one: '{{count}} task', other: '{{count}} tasks' },
  countPullRequests: {
    one: '{{count}} pull request',
    other: '{{count}} pull requests',
  },
  countChecks: { one: '{{count}} check', other: '{{count}} checks' },
  countReviewRequests: {
    one: '{{count}} review request',
    other: '{{count}} review requests',
  },
  countReviews: { one: '{{count}} review', other: '{{count}} reviews' },
  countCalls: { one: '{{count}} call', other: '{{count}} calls' },
  countReminders: { one: '{{count}} reminder', other: '{{count}} reminders' },
  countEvents: { one: '{{count}} event', other: '{{count}} events' },
  countInboxes: { one: '{{count}} inbox', other: '{{count}} inboxes' },
  countTeamJoins: {
    one: '{{count}} team join',
    other: '{{count}} team joins',
  },
  countSharingChanges: {
    one: '{{count}} email sharing change',
    other: '{{count}} email sharing changes',
  },
  countAgentRuns: {
    one: '{{count}} agent run',
    other: '{{count}} agent runs',
  },
  countQuestions: { one: '{{count}} question', other: '{{count}} questions' },
  countRoutineRuns: {
    one: '{{count}} routine run',
    other: '{{count}} routine runs',
  },
  countSignIns: {
    one: '{{count}} agent sign-in',
    other: '{{count}} agent sign-ins',
  },
  countSetups: {
    one: '{{count}} computer setup',
    other: '{{count}} computer setups',
  },
  countPings: { one: '{{count}} ping', other: '{{count}} pings' },
  countNotifications: {
    one: '{{count}} notification',
    other: '{{count}} notifications',
  },
  accountManagerApproved: 'was approved to manage your account',
  accountManagerClaimed: 'now has access to your account',
  accountManagerFirstUsed: 'started acting on your account',
  countAccountManagerNotices: {
    one: '{{count}} account manager notice',
    other: '{{count}} account manager notices',
  },
};
