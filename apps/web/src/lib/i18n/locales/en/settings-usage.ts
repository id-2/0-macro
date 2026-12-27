export default {
  title: 'Usage',
  monthlyLimit: 'Monthly limit',
  closeInfo: 'Close usage explanation',
  infoWhat:
    'Your monthly usage includes AI agent chat usage and AI document editing.',
  infoHow:
    "The percentage shows how much of your plan's included usage you've used in the current period. On paid plans, usage credits let you continue after you reach your monthly limit. On the Free plan, subscribe to a paid plan for more usage.",
  autoReload: 'Auto-Reload',
  autoReloadDescription:
    'Set balance thresholds and a monthly spending limit for automatic credit purchases.',
  autoReloadTeam: 'Auto-reload adds credits to your team’s shared balance.',
  minimum: 'Minimum balance',
  minimumHint:
    'Automatically purchase credits when my balance drops below this amount.',
  target: 'Target balance',
  targetHint: 'Bring my balance back to this amount if I hit my minimum.',
  maximum: 'Maximum monthly spend (optional)',
  maximumHint:
    'Limit the total amount of credits purchased through auto-reload each month. Leave blank for no limit.',
  noLimit: 'No limit.',
  paymentMethod: 'Payment method',
  paymentMethodHint: 'Choose or add a payment method in your billing portal.',
  openingPortal: 'Opening billing portal…',
  managePayment: 'Manage payment methods',
  chargeTitle: 'Your card will be automatically charged',
  chargeHint:
    'Enabling auto-reload will charge your card every time you drop below your minimum balance. You can disable it in settings at any time.',
  cancel: 'Cancel',
  turnOff: 'Turn off',
  saving: 'Saving…',
  save: 'Save',
  turnOnReload: 'Turn on auto-reload',
  closeReload: 'Close Auto-Reload',
  needMore: 'Need more usage?',
  sharedCredits: 'These credits are shared by your entire team.',
  chooseAmount: 'Choose an amount to start. You can always buy more later.',
  creditAmount: 'Credit amount',
  other: 'Other',
  customAmount: 'Custom credit amount in dollars',
  enterAmount: 'Enter amount',
  teamCredits: 'Team usage credits',
  credits: 'Usage credits',
  total: 'Total',
  chargedOwner: "Charged right away to your team owner's card on file.",
  charged: 'Charged right away to your card on file.',
  charging: 'Charging…',
  buy: 'Buy {{amount}} in credits',
  viewPlans: 'View plans',
  closePurchase: 'Close credit purchase',
  reloadLimitReached: 'Monthly auto-reload {{amount}} limit reached',
  resetsOn: 'resets {{date}}',
  askAdjust: 'Ask your team owner to adjust the limit or add credits.',
  adjustLimit: 'Adjust limit',
  addCredits: 'Add credits',
  aboutMonthly: 'About monthly usage',
  unlimited: 'Unlimited',
  used: '{{percent}}% used',
  resets: 'Resets {{date}}',
  buyRejected: 'The purchase was refused: {{reason}}',
  buyFailed: "Couldn't buy credits. Please try again.",
  previewPurchases:
    'Credit purchases are disabled during the developer preview.',
  unlimitedNotice:
    'Your plan includes unlimited AI usage. No additional credits are needed.',
  subscribeForCredits:
    'Subscribe to a paid plan to buy additional usage credits.',
  amountInvalid:
    'Enter an amount greater than $0, using at most two decimal places.',
  amountUnsupported:
    'Custom credit amounts are not available yet. Choose {{amounts}}.',
  leftTeam:
    "{{left}} of your team's {{limit}} monthly credit limit is left. Ask your team owner to raise it.",
  leftOwn:
    '{{left}} of your {{limit}} monthly credit limit is left. Raise it in Automatic reload settings.',
  teamNoCard:
    "Your team doesn't have a card on file. Ask your team owner to add one.",
  teamCardVerify:
    "Your team's card needs verification. Ask your team owner to buy credits or update the card.",
  checkoutFailed: "Couldn't open checkout. Please try again.",
  teamDeclined:
    "Your team's card was declined. Ask your team owner to update it.",
  declined:
    'Your card was declined. Update your payment method, then try again.',
  added: 'Added {{amount}} in credits.',
  addedResend: 'Added {{amount}} in credits. Resend your message.',
  reloadOnResend: 'Auto-reload is on. Resend your message.',
  reloadOnFailed: "Couldn't turn on auto-reload. Please try again.",
  limitInvalid: 'Enter a monthly spend limit in dollars, or leave it blank.',
  previewReload:
    'Developer preview. These settings only change this preview and will not charge your card.',
  payerOnly:
    'Only the account that pays for this plan can change automatic reload.',
  reloadChargeFailed:
    'Your last automatic reload could not be charged. Update your payment method, then save to try again.',
  reloadSaveFailed: "Couldn't save Auto-Reload settings. Please try again.",
  paymentFailed: "Couldn't open payment methods. Please try again.",
  amountsInvalid:
    'Enter dollar amounts greater than $0, using at most two decimal places.',
  targetTooLow:
    'Target balance must be greater than minimum balance by at least {{amount}}.',
  targetTooHigh: 'Target balance can be at most {{amount}}.',
  limitTooLow:
    'Monthly spend limit must be at least {{amount}}, or leave it blank.',
  launchTitle: 'AI billing changes take effect on October 8, 2026.',
  launchHint: 'Usage is not metered until these changes take effect.',
  loadFailed: "Couldn't load usage. Please try again.",
  retry: 'Try again',
  personalLimit: 'This is your personal monthly usage limit.',
  needMoreAi: 'Need more AI usage?',
  subscribe: 'Subscribe to a paid plan to keep going.',
  teamCreditsTitle: 'Team Usage Credits',
  creditsTitle: 'Usage Credits',
  teamCreditsHint: 'Credits are shared by your entire team.',
  creditsHint:
    'Buy credits or turn on automatic reload to continue using Rox AI when you reach usage limits',
  remaining: '{{amount}} credits remaining',
  teamBalance: 'Shared team balance',
  balance: 'Current balance',
  addMore: 'Add more',
  reloadLabel: 'Automatic reload',
  reloadPaused:
    'Paused — payment failed. Update your payment method, then save to retry.',
  reloadTeamHint: 'Reloads credits for your entire team.',
  configureReload: 'Configure Automatic reload',
  reloadOn: 'Currently on',
  reloadOff: 'Currently off',
  reloadPausedOn: 'Paused after a failed payment. Setting currently on',
  reloadPausedOff: 'Paused after a failed payment. Setting currently off',
  reloadLimitOn: 'Monthly limit reached. Setting currently on',
  teamBalanceLimit:
    "Shared team balance. You can add {{left}} more this month, within your team's {{limit}} limit.",
  statsTitle: 'Public inference stats (stats.rox.one)',
  statsHint:
    'Your @username is shown on the public leaderboard by default. Hiding it keeps your rank and totals masked as hidden; Rox admins always see the real handle.',
  statsShow: 'Show my @username on the leaderboard',
  statsPublic:
    'Visible: your @username and public profile link appear on stats.rox.one.',
  statsMasked:
    'Hidden: public visitors see a masked profile; only you and Rox admins see your @username.',
  statsHide: 'Hide username',
  statsShowAction: 'Show username',
  observability: 'Observability and Statistics',
  observabilityHint: 'Models, harness savings, errors, and session traces.',
  openStats: 'Open stats.rox.one',
  myProfile: 'My profile (@{{handle}})',
  adminStudio: 'Admin Studio',
  statsUnreachable: 'Unable to reach stats.rox.one. Please try again.',
  statsSignIn: 'Sign in on stats.rox.one to sync visibility.',
  statsFailed: 'Failed to update visibility preference.',
  loading: 'Loading usage',
  minimumInvalid: 'Enter a minimum balance greater than $0.',
};
