export default {
  bitrixName: 'Bitrix24',
  fieldToken: 'Bot token',
  fieldServer: 'VK Teams API address',
  fieldWebhook: 'Inbound webhook address',
  howTo: 'How to connect',
  connectBody:
    'Connect a bot of your own. Rox works through it, not through your personal {{provider}} account, so it sees only the chats this bot was added to.',
  signedOutBody:
    '{{provider}} no longer accepts the saved access. Enter a current one so that chats keep syncing.',
  bitrixSignedOutBody:
    'Bitrix24 no longer accepts the saved webhook. If it works again, enter it and the chats keep syncing. With another webhook Rox registers a new bot: add it to the chats and add the chats to Rox again.',
  sealed:
    'Rox checks the entry with the service, stores it encrypted and never shows it again.',
  connecting: 'Checking with {{provider}}…',
  telegramStepCreate:
    'In Telegram, open @BotFather and send /newbot. An existing bot works too, if no other program uses it.',
  telegramStepToken: 'Copy the token @BotFather gives you and paste it below.',
  telegramStepAdd:
    'Add the bot to your groups. To let it see every message, make it an administrator there.',
  maxStepCreate:
    "Create a bot on MAX's platform for partners. MAX lets only verified profiles create one.",
  maxStepToken: "Copy the bot's token from its settings and paste it below.",
  maxStepAdd:
    'Add the bot to your groups and make it an administrator: MAX sends group messages to administrators only.',
  vkTeamsStepCreate: 'In VK Teams, write /newbot to Metabot.',
  vkTeamsStepToken:
    "Paste the bot's token below, with the API address of your company's server. Your VK Teams administrator knows it. The server has to be reachable from the internet.",
  vkTeamsStepAdd: 'Add the bot to the chats you need.',
  bitrixStepCreate:
    'In your Bitrix24, open Developer resources → Other → Inbound webhook.',
  bitrixStepToken:
    'Give the webhook the chat bot permission (imbot), save it, and paste its address below.',
  bitrixStepAdd:
    'Rox registers a bot named Rox in your Bitrix24. Add it to the chats you need.',
  larkStepCreate:
    'In Lark Developer Console, create a custom app and turn on its bot.',
  larkStepScopes:
    'Give the app the permissions im:message, im:chat:readonly and im:resource, and the one to get all messages in groups. Publish a version.',
  larkStepToken: "Paste the app's App ID and App Secret below.",
  larkStepAdd: 'Add the bot to the groups you need.',
  ownerFact:
    'Only you. The {{provider}} bot is yours: nobody else in Rox can connect it, add chats from it, or write as it. You can connect one bot at a time.',
  telegramAccess:
    'Rox sees only what Telegram gives the bot, never your personal chats. In a group a bot sees commands, replies to it and mentions; it sees every message if it is an administrator or its privacy mode is off. Rox keeps messages only from chats you add.',
  maxAccess:
    'Rox sees only what MAX gives the bot, never your personal chats. MAX sends group messages while the bot is an administrator there. Rox keeps messages only from chats you add.',
  vkTeamsAccess:
    "Rox sees only what VK Teams gives the bot, never your personal chats. Your company's server decides which group messages that is. Rox keeps messages only from chats you add.",
  bitrixAccess:
    'The bot Rox registers sees every message in the chats it is added to, and nothing else. Rox keeps messages only from chats you add.',
  larkAccess:
    "The bot sees the groups it is added to, if the app may read all group messages. Direct chats and groups with people outside your company can't be connected: Lark doesn't give them to it. Rox keeps messages only from groups you add.",
  telegramSync:
    "New messages and edits arrive on their own. Telegram doesn't report deletions, so a message deleted there stays in Rox. It keeps unread events for 24 hours: after a longer break some messages are lost.",
  maxSync:
    'New messages, edits and deletions arrive on their own. Rox asks MAX for them; MAX recommends another way for constant use, so a very busy bot may miss some.',
  vkTeamsSync:
    "New messages, edits and deletions arrive on their own. VK Teams doesn't state how long it keeps unread events, so messages may be lost after a break.",
  bitrixSync:
    'New messages, edits and deletions arrive on their own. Bitrix24 keeps unread events for 24 hours: after a longer break some messages are lost.',
  larkSync:
    "New messages arrive on their own. Rox doesn't learn about edits and deletions made in Lark.",
  historyFact:
    "None. A chat you add starts empty: a bot can't read what was written before.",
  larkHistory:
    "None. A group you add starts empty. Lark has earlier messages, but Rox doesn't import them.",
  textLimit: {
    one: 'Up to {{count}} character per message.',
    other: 'Up to {{count}} characters per message.',
  },
  files: 'Files up to 32 MB.',
  telegramFiles: 'Files: up to 32 MB from Rox, up to 20 MB from Telegram.',
  bitrixFiles: 'Files up to 32 MB, but not as a reply to a message.',
  larkFiles:
    "Files up to 30 MB; an image over 10 MB is sent as a file, and text goes separately. Stickers don't arrive.",
  fileTypes:
    'Types: JPEG, PNG, WebP, MP4, PDF, plain text, MP3, OGG, AAC and M4A. Others, such as Word documents and archives, are not passed on.',
  changeLimit: {
    one: 'A message sent from Rox can be edited or deleted for {{count}} minute.',
    other:
      'A message sent from Rox can be edited or deleted for {{count}} minutes.',
  },
  unsupported:
    "Everyone in the chat sees your messages as the bot's. Reactions, mentions, calls and the member list aren't supported.",
  disconnectFact:
    'Rox deletes the saved access and stops reading and sending. Chats you added, their history and access given to others stay. The access itself keeps working in {{provider}} until you revoke it there.',
  bitrixDisconnect:
    'Rox deletes the webhook address and stops reading and sending. Chats you added, their history and access given to others stay. The bot and the webhook remain in Bitrix24: delete them there.',
  neverSynced: 'not synced yet',
  synced: 'synced {{time}}',
  options: '{{provider}} bot options',
  aboutBody: 'Your {{provider}} bot. Only the chats you add reach Rox.',
  search: 'Search {{provider}} chats',
  searchPlaceholder: 'Search chats',
  noneChosen:
    'The bot is connected, but no chat is added yet. Rox keeps messages only from chats you add, and only you see them until you share one.',
  noMatches: 'No chats found.',
  empty:
    "No chats yet. {{provider}} doesn't list a bot's chats, so a chat appears here once something happens in it: add the bot to a group, or write to it.",
  emptyLark:
    'No groups yet. Add the bot to a group in Lark, and the group appears here within a few minutes.',
  openNamed: 'Open {{name}}',
  botLeft: 'The bot is no longer in this chat, so nothing new arrives.',
  botReadOnly: "The bot can read this chat but can't write in it.",
  privacyMode:
    "This bot's privacy mode is on: in groups where it isn't an administrator Rox gets only commands, replies to the bot and mentions. To get every message, make the bot an administrator, or turn privacy mode off in @BotFather and add the bot to the group again.",
  partialReading: "This bot doesn't get every message of its groups.",
  inUse:
    "Another program already receives this bot's messages, and {{provider}} sends them to one only. Turn that program or its webhook off, or use a separate bot.",
  notActive:
    "The Lark app isn't published or its bot is off. Publish a version of the app and try again.",
  notAllowed:
    "{{provider}} doesn't let this bot do what Rox needs. Check its permissions.",
  syncLimited: '{{provider}} asked to wait, so new messages arrive late.',
  syncUnavailable:
    "Rox can't reach {{provider}} right now, so new messages don't arrive. It keeps trying.",
  syncFailed:
    "Rox can't read this bot's messages in {{provider}} right now. It keeps trying.",
  invalidFields: 'Fill in every field and check that nothing was cut off.',
  invalidWebhook:
    "This isn't an inbound webhook address. It starts with https:// and ends with /rest/, a number and a code.",
  invalidServer:
    "Rox can't use this address. Enter the server's public https:// address.",
  tokenRefused:
    "{{provider}} doesn't accept this token. Copy it again in full.",
  webhookRefused:
    "Bitrix24 doesn't accept this webhook. Check that it isn't deleted and has the imbot permission.",
  appRefused:
    "Lark doesn't accept this App ID and App Secret. Copy both again.",
  alreadyConnected:
    'This bot is already connected to Rox, or you have another one connected. Disconnect it first.',
  connectLimited: 'Too many requests. Wait a minute and connect again.',
  unavailable: "{{provider}} didn't answer. Try again in a few minutes.",
  unreachable: "Couldn't reach Rox. Check your connection and try again.",
  connectFailed: "Couldn't connect the {{provider}} bot. Try again.",
  disconnected: 'The {{provider}} bot is disconnected.',
  disconnectFailed: "Couldn't disconnect the {{provider}} bot. Try again.",
  disconnectTitle: 'Disconnect the {{provider}} bot?',
  addGone: 'The bot is no longer in this chat.',
  addAlready: 'This chat is already in Rox.',
  addDisconnected:
    'The bot is disconnected. Connect it again and add the chat.',
  addLimited:
    'Too many requests at once. Wait a second and add the chat again.',
  addFailed: "Couldn't add the chat. Try again.",
  unknown:
    "Couldn't check the {{provider}} connection, so its state is unknown.",
  offTitle: '{{provider}} is off',
  offBody:
    'This Rox has {{provider}} turned off. Whoever runs the server can turn it on. Chats added earlier stay readable.',
  offConnected:
    'Your bot {{name}} is still connected: Rox keeps its access but does not read or send.',
  listUnknown: "Couldn't check the other messengers",
  backToExternal: 'Back to External',
};
