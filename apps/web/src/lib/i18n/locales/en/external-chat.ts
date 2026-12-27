export default {
  title: 'WhatsApp',
  reconnectDescription:
    'WhatsApp signed this device out. Link it again to keep your chats syncing.',
  connectDescription:
    'Link your personal WhatsApp as a linked device. Only chats you choose come into Rox.',
  phoneHint:
    'To link, open Rox on a computer, go to External → WhatsApp, and scan the code it shows with this phone.',
  reconnect: 'Reconnect',
  connect: 'Connect',
  yourWhatsApp: 'Your WhatsApp',
  connected: 'Connected',
  accountOptions: 'WhatsApp account options',
  disconnect: 'Disconnect',
  externalTitle: 'External',
  sidebarLabel: 'External navigation',
  inRox: 'In Rox',
  chatsInRox: '{{provider}} chats in Rox',
  backTo: 'Back to {{provider}}',
  loadingPage: 'Loading WhatsApp',
  loadingAccount: 'Checking your WhatsApp connection',
  loadingChats: 'Loading chats',
  chatsLoadFailed: "Couldn't load your chats.",
  accountLoadFailed:
    "Couldn't check your WhatsApp connection, so Rox doesn't know whether it's connected.",
  sideChecking: 'Checking connection…',
  sideUnknown: 'Connection unknown',
  sideNotConnected: 'Not connected',
  sideSignedOut: 'Signed out. Reconnect',
  sideNoneChosen: 'Connected, no chats chosen',
  notConnected: 'Not connected',
  signedOut: 'Signed out',
  noneChosenTitle: 'WhatsApp is connected, but no chats are chosen',
  noneChosenBody:
    'Rox keeps messages only from chats you add. Choose a chat below and press “Add to Rox”. Only you see it until you share it.',
  beforeConnecting: 'What to know before connecting',
  about: 'About this connection',
  aboutDescription:
    'Your WhatsApp as a linked device, with only the chats you choose in Rox.',
  readOnly: 'Read-only',
  readOnlyDirect: 'You can read this chat. Only its owner can reply.',
  readOnlyGroup:
    "You can read this group. Your {{provider}} isn't in it, so you can't send.",
  directMessages: 'Direct messages',
  groups: 'Groups',
  communities: 'Communities',
  contacts: 'Contacts',
  announcements: 'Announcements',
  search: 'Search WhatsApp chats',
  searchPlaceholder: 'Search chats and contacts',
  newChat: 'New chat',
  noMatches:
    'No chats or contacts match your search. To message someone else, start a new chat with their number.',
  allAdded: 'Every WhatsApp chat you can add is already in Rox.',
  noChatsAtAll:
    'WhatsApp has not sent any chats yet. They appear here as your phone sends them.',
  disconnectFailed: "Couldn't disconnect WhatsApp. Try again.",
  disconnected:
    'Disconnected. Rox will disappear from WhatsApp → Linked devices on your phone shortly.',
  disconnectedLocally:
    'Disconnected in Rox. To finish, remove Rox under WhatsApp → Linked devices on your phone.',
  disconnectTitle: 'Disconnect WhatsApp?',
  disconnectBody:
    'Rox stops syncing and sending from this account. Chats and their history stay in Rox.',
  startFailed: "Couldn't start linking WhatsApp. Try again.",
  add: 'Add to Rox',
  addNamed: 'Add to Rox: {{name}}',
  adding: 'Adding…',
  open: 'Open',
  openShared: 'Open {{name}}, shared with you by {{owner}}',
  sharedBy: 'Shared with you by {{owner}}',
  cannotAddTitle: "Can't be added",
  cannotAddCount: "Can't be added ({{count}})",
  kindDirect: 'Direct chat',
  kindGroup: 'Group',
  kindCommunityGroup: 'Community group',
  kindAnnouncements: 'Announcement group',
  archived: 'Archived',
  today: 'Today',
  yesterday: 'Yesterday',
  cannotNotInGroup: "Your WhatsApp isn't in this group anymore",
  cannotCommunity:
    'A community has no messages of its own; add one of its groups',
  cannotOwnChat: "Your chat with yourself can't be added",
  cannotNotInList: "This chat isn't in your WhatsApp chat list yet",
  addNotAllowed:
    "Your WhatsApp isn't allowed to add this chat. Check that you're still in it.",
  addGone: 'This chat is no longer on your WhatsApp.',
  addAlready: 'This chat is already in Rox.',
  addDisconnected:
    'Your WhatsApp is disconnected. Reconnect it, then add the chat.',
  addRateLimited:
    'Too many requests at once. Wait a second, then add it again.',
  addBusy: 'Rox is catching up with your WhatsApp. Try again in a moment.',
  addServerError:
    'Rox hit an error adding this chat. If it keeps happening, tell us.',
  addUnavailable: 'WhatsApp is temporarily unavailable. Try again in a moment.',
  addRejected: "WhatsApp didn't accept this chat: {{detail}}.",
  addSignedOut: 'Your Rox session expired. Sign in again to add this chat.',
  addUnreachable: "Couldn't reach Rox. Check your connection and try again.",
  teammate: 'a teammate',
  unreadMessages: {
    one: '{{count}} unread message',
    other: '{{count}} unread messages',
  },
  newChatTitle: 'New WhatsApp chat',
  newChatDescription: 'Message anyone on WhatsApp by their phone number.',
  phoneNumber: 'Phone number',
  phonePlaceholder: '+ country code and number',
  lookingUp: 'Looking up…',
  startChat: 'Start chat',
  numberInvalid: 'Enter the full number, starting with + and the country code.',
  numberNotFound: "{{phoneNumber}} isn't on WhatsApp.",
  numberNoAnswer:
    "WhatsApp didn't answer. Check that your phone is online, then try again.",
  numberLimited:
    "You've looked up many numbers recently. WhatsApp blocks accounts that check too many, so try again in an hour.",
  importTitle: 'Import WhatsApp history',
  importAction: 'Import',
  importFailed: "Couldn't start importing your WhatsApp history. Try again.",
  importPromptOne:
    'Open WhatsApp on your phone and keep it open, then import the earlier messages of {{name}}.',
  importPromptMany: {
    one: 'Open WhatsApp on your phone and keep it open, then import earlier messages of {{count}} chat.',
    other:
      'Open WhatsApp on your phone and keep it open, then import earlier messages of {{count}} chats.',
  },
  pairTitle: 'Link WhatsApp',
  stepOpen: 'Open WhatsApp on your phone',
  stepSettings: 'Go to Settings → Linked devices',
  stepLink: 'Tap Link a device',
  stepScan: 'Point your phone at this code',
  codeRefreshing: 'Refreshing code…',
  codePreparing: 'Preparing code…',
  codeLabel: 'Scan this code with WhatsApp on your phone',
  codeExpired: 'Code expired',
  codeNew: 'Show a new code',
  codeNewFailed: "Couldn't get a new code. Try again.",
  codeType:
    'In WhatsApp, open Linked devices, tap Link with phone number instead, and enter this code.',
  pairScan: 'Scan this code with the phone that has your WhatsApp account.',
  pairType: 'Enter this code on the phone that has your WhatsApp account.',
  pairPasskey: 'WhatsApp wants to confirm it’s you before linking.',
  pairConnected: 'Your phone linked WhatsApp to Rox.',
  pairAgain: 'Get a new code to try again.',
  pairLoading: 'Linked. Loading your chats…',
  pairCancelled: 'Linking was cancelled.',
  pairFailed: "Linking didn't finish.",
  passkeyTitle: 'Confirm on your desktop',
  passkeyIntro:
    "WhatsApp asks you to confirm this link with your phone's passkey. Keep Bluetooth on and your phone nearby.",
  passkeyCodeLabel: "Scan this code with your phone's camera to confirm",
  passkeyCodeHint: "Scan with your phone's camera, not WhatsApp.",
  passkeyTouch: 'Confirm on your phone.',
  passkeyChecking: 'Checking with WhatsApp…',
  passkeyWaiting: 'Waiting for your phone…',
  passkeyConfirm: 'Confirm with passkey',
  passkeyHandoff:
    "WhatsApp asks for your phone's passkey, which only the Rox desktop app can use. Finish this same request there.",
  passkeyContinue: 'Continue in Rox desktop',
  passkeyUnsupported:
    "WhatsApp asks for your phone's passkey, which only the Rox desktop app can use. Start linking again from Rox on your computer.",
  passkeyInvalid:
    'This connection request is no longer valid. Start connecting again.',
  passkeyUnverified:
    'Your phone did not verify you. Unlock your phone and try again.',
  passkeyUpdate:
    'Update Rox desktop to confirm WhatsApp passkeys, then try again.',
  passkeyUnavailable:
    'WhatsApp authentication was cancelled or unavailable. Check Bluetooth, keep your phone nearby, and try again.',
  passkeyUnfinished:
    'WhatsApp authentication could not finish. Check Bluetooth and try again.',
  passkeyNotPassed:
    "Your phone confirmed, but Rox couldn't pass it on to WhatsApp. Try again.",
};
