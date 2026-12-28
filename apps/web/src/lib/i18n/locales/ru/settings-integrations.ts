export default {
  connectionsOutage:
    'Сейчас наблюдается сбой на стороне провайдера сторонних ИИ-подключений (MCP).',

  title: 'Интеграции',
  description:
    'Почта, календари, репозитории и приложения, с которыми работают Rox и ваши агенты.',
  loading: 'Загрузка интеграций',
  loadFailed:
    'Не удалось проверить подключения, поэтому их состояние неизвестно. Ничего не отключено.',
  search: 'Поиск интеграций',
  noMatches: 'По запросу «{{query}}» ничего не найдено.',
  noneInFilter: 'Здесь пока ничего нет.',
  addCustom: 'Добавить MCP-сервер',
  filterLabel: 'Какие интеграции показать',
  filterAll: 'Все',
  filterConnected: 'Подключённые',
  filterNative: 'Встроенные',
  filterMcp: 'MCP',
  filterNativeHint:
    'С этими сервисами работает сам Rox: синхронизирует их данные или показывает их в своих разделах.',
  filterMcpHint:
    'Агенты обращаются к этим приложениям через MCP-сервер, когда вы их попросите. Пока вы не запустите импорт, в Rox ничего не копируется.',
  columnName: 'Название',
  columnStatus: 'Состояние',
  columnActions: 'Действия',
  kindNative: 'Встроено в Rox',
  kindMcp: 'MCP-сервер',

  statusConnected: 'Подключено',
  statusDisabled: 'Выключено',
  statusOff: 'Выключено',
  statusPaused: 'Приостановлено',
  statusNotConnected: 'Не подключено',
  statusNeedsAttention: 'Требует внимания',
  statusNeedsReconnecting: 'Нужно подключить заново',
  statusReconnectRequired: 'Нужно подключить заново',
  statusSignInRequired: 'Нужно войти',
  statusMoreAccessNeeded: 'Нужно больше прав',
  statusMeetingsDontSync: 'Подключено · Встречи не синхронизируются',
  statusChecking: 'Проверка…',
  statusUnknown: 'Неизвестно',
  statusSetUpSeparately: 'Настраивается отдельно',
  statusSyncing: 'Подключено · Синхронизация',
  statusSyncError: 'Ошибка синхронизации',
  statusSyncOff: 'Синхронизация выключена',
  statusMailboxUnavailable: 'Почтовый ящик недоступен',
  statusRemoving: 'Удаление данных…',
  accountCount: {
    one: '{{count}} аккаунт',
    few: '{{count}} аккаунта',
    many: '{{count}} аккаунтов',
    other: '{{count}} аккаунта',
  },

  connect: 'Подключить',
  connectNamed: 'Подключить {{name}}',
  connectingNamed: 'Подключение {{name}}',
  addAccount: 'Добавить аккаунт',
  connectGmailNamed: 'Подключить аккаунт Google Workspace',
  connectOutlookNamed: 'Подключить аккаунт Outlook',
  connectImapNamed: 'Подключить ящик IMAP',
  manage: 'Управлять',
  manageNamed: 'Управлять {{name}}',
  reconnect: 'Подключить заново',
  reconnectNamed: 'Подключить {{app}} заново',
  grantAccess: 'Дать доступ',
  signIn: 'Войти',
  signInNamed: 'Войти в {{name}}',
  enable: 'Включить',
  disable: 'Выключить',
  resume: 'Возобновить',
  setUp: 'Настроить',
  importAction: 'Импорт',
  importNamed: 'Импорт из {{name}}',
  configureGithubApp: 'Настроить приложение GitHub',
  agentTools: 'Инструменты агентов',
  more: 'Другие действия',
  details: 'Подробнее',
  detailsNamed: 'Подробнее: {{name}}',

  disconnectTitle: 'Отключить от Rox',
  disconnectNamed: 'Отключить {{app}}',
  disconnectBody: 'Отключить {{app}}?',
  disconnectConfirm: 'Отключить',
  disconnectGithubBody:
    'Отключить GitHub? Ваш аккаунт GitHub будет отвязан от Rox, а он нужен и для работы с запросами на слияние.',
  removeTitle: 'Удалить',
  removeBody: 'Удалить {{app}}?',
  removeConfirm: 'Удалить',

  connectedToast: 'Подключено: {{name}}',
  connectFailed: 'Не удалось подключить {{name}}',
  disconnectFailed: 'Не удалось отключить',
  disconnectNamedFailed: 'Не удалось отключить {{name}}',
  removeFailed: 'Не удалось удалить',
  updateConnectorFailed: 'Не удалось изменить подключение',
  updateServerFailed: 'Не удалось изменить сервер',
  addServerFailed: 'Не удалось добавить сервер',

  addServerTitle: 'Добавить MCP-сервер',
  addServerHint:
    'Агенты смогут вызывать инструменты этого сервера. Добавляйте только те серверы, которым доверяете.',
  serverName: 'Название',
  serverNamePlaceholder: 'Мой MCP-сервер',
  serverUrl: 'URL',
  adding: 'Добавление…',
  saving: 'Сохранение…',
  save: 'Сохранить',

  gmailDescription:
    'Синхронизирует ящики Gmail и Google Workspace с разделами «Почта» и «Календарь».',
  outlookDescription:
    'Синхронизирует ящики Outlook.com и Microsoft 365 с разделами «Почта» и «Календарь».',
  imapDescription: 'Чтение и отправка писем через ваш почтовый сервер.',
  githubDescription:
    'Проверка запросов на слияние и их состояние в Rox, доступ агентов к репозиториям.',
  granolaDescription:
    'Импортирует встречи из Granola в раздел «Звонки», чтобы их расшифровки были доступны агентам и памяти команды.',
  linearDescription:
    'ИИ в Rox создаёт, читает и изменяет задачи Linear, не выходя из Rox.',
  notionDescription: 'ИИ в Rox ищет по вашим страницам и вики.',
  slackDescription:
    'ИИ в Rox ищет по перепискам и публикует сообщения от вашего имени.',
  githubAgentDescription:
    'ИИ в Rox отвечает на вопросы о ваших репозиториях, запросах на слияние и задачах.',
  macroMcpName: 'Claude Code, Codex и ChatGPT',
  macroMcpDescription:
    'Работайте со своим пространством Rox из Claude Code, Codex, ChatGPT, Claude.ai и сред разработки через MCP-сервер Rox.',
  macroMcpSetUpNamed: 'Настроить Rox в ИИ-приложениях',
  localAgentsName: 'Агенты для кода на вашем компьютере',
  localAgentsDescription:
    'Свяжите компьютер с Rox, чтобы агенты работали на нём в Claude Code, Codex, OpenCode, OpenClaw или Hermes, а каждая сессия передавалась в Rox.',
  localAgentsSetUpNamed: 'Настроить агентов на компьютере',
  agentAppDescription:
    'Агенты могут использовать {{name}}, когда вы их попросите. В Rox ничего не копируется.',
  importFilesDescription:
    'Можно импортировать на ваш Диск: {{items}}. Или подключите {{name}}, чтобы агенты работали с ним без копирования.',
  importTasksDescription:
    'Можно импортировать в «Задачи»: {{items}}. Или подключите {{name}}, чтобы агенты работали с ним без копирования.',
  importCrmDescription:
    'Можно импортировать в CRM: {{items}}. Или подключите {{name}}, чтобы агенты работали с ним без копирования.',
  importChannelsDescription:
    'Можно импортировать в Rox: {{items}}. Или подключите {{name}}, чтобы агенты работали с ним без копирования.',

  catalogLoading: 'Загрузка приложений',
  catalogFailed: 'Не удалось загрузить каталог приложений.',
  catalogMoreFailed:
    'Не удалось загрузить остальные приложения. Список неполный.',
  catalogPartial: {
    one: 'Показано {{count}} приложение, это не весь каталог.',
    few: 'Показано {{count}} приложения, это не весь каталог.',
    many: 'Показано {{count}} приложений, это не весь каталог.',
    other: 'Показано {{count}} приложения, это не весь каталог.',
  },
  catalogLoadingMore: {
    one: 'Показано {{count}} приложение, загружаются остальные…',
    few: 'Показано {{count}} приложения, загружаются остальные…',
    many: 'Показано {{count}} приложений, загружаются остальные…',
    other: 'Показано {{count}} приложения, загружаются остальные…',
  },
  catalogComplete: {
    one: 'Каталог загружен полностью. Приложений в списке: {{count}}.',
    few: 'Каталог загружен полностью. Приложений в списке: {{count}}.',
    many: 'Каталог загружен полностью. Приложений в списке: {{count}}.',
    other: 'Каталог загружен полностью. Приложений в списке: {{count}}.',
  },
  catalogLoadMore: 'Загрузить ещё',

  factOwner: 'Чьё подключение',
  factAccess: 'Доступ и разрешения',
  factSync: 'Синхронизация',
  factHistory: 'История',
  factLimits: 'Ограничения',
  factDisconnect: 'Если отключить',
  factCategories: 'Категории',
  ownerInbox:
    'Почтовый аккаунт, в который вы войдёте. Он добавляется к вашему аккаунту Rox.',
  ownerInboxes: 'Ваши ящики: {{accounts}}.',
  ownerSharedInboxes:
    'Ящики, к которым вам дали доступ их владельцы: {{accounts}}.',
  gmailAccess:
    'Rox просит у Google разрешение читать, отправлять и упорядочивать письма, читать контакты и менять основные настройки почты. Доступ к календарю выдаётся отдельно.',
  outlookAccess:
    'Rox просит у Microsoft разрешение читать, отправлять и упорядочивать письма, менять настройки ящика и читать контакты. Доступ к календарю выдаётся отдельно.',
  imapAccess:
    'Rox входит на ваш почтовый сервер с адресом и паролем, которые вы введёте, чтобы читать и отправлять письма. Пароль хранится в зашифрованном виде.',
  mailSync:
    'Новые письма синхронизируются сами. Rox показывает состояние синхронизации, но не сообщает время последней.',
  mailHistory: 'Письма, которые уже есть в ящике, загружаются в фоне.',
  mailDisconnect:
    'Ящики удаляются в разделе «Настройки → Почта». При удалении своего ящика его письма стираются из Rox, отменить это нельзя. Чужой ящик и его данные остаются у владельца.',
  githubOwner: 'Аккаунт GitHub, который вы привяжете к своему аккаунту Rox.',
  githubOwnerNamed:
    'Аккаунт GitHub @{{username}}, привязанный к вашему аккаунту Rox.',
  githubAccess:
    'Запросы на слияние и репозитории. Репозитории вы выбираете на GitHub при установке приложения Rox.',
  githubSync:
    'Запросы на слияние синхронизируются из репозиториев, где установлено приложение Rox для GitHub. Время последней синхронизации Rox не сообщает.',
  githubDisconnect:
    'Rox перестанет синхронизировать запросы на слияние, а агенты потеряют доступ к репозиториям, пока вы не подключите GitHub снова.',
  granolaOwner: 'Аккаунт Granola, ключ которого вы введёте.',
  granolaAccess:
    'Заметки и расшифровки, доступные этому ключу. Нужен ключ API тарифа Granola Business или Enterprise.',
  granolaSync:
    'Новые встречи импортируются как личные звонки, когда Granola подготовит итоги. Время последней синхронизации Rox не сообщает.',
  granolaHistory: 'Более ранние встречи могут не импортироваться.',
  granolaDisconnect:
    'Новые расшифровки встреч из Granola перестанут импортироваться в Rox. Уже импортированные звонки останутся.',
  retryNamed: 'Повторить: {{name}}',
  appOwner:
    'Аккаунт {{name}}, в который вы войдёте или ключ которого введёте. Подключение принадлежит вашему аккаунту Rox.',
  appAccess:
    'Агенты действуют в {{name}} с правами этого аккаунта. Если {{name}} попросит войти, список разрешений появится до вашего согласия. С API-ключом агенты получат всё, что разрешает ключ.',
  appSync:
    'В фоне ничего не синхронизируется: агенты обращаются к {{name}}, когда это нужно.',
  appHistory:
    'При подключении в Rox ничего не копируется. Импорт, если он доступен, запускается отдельно, и вы выбираете, что скопировать.',
  appDisconnect: 'Агенты потеряют доступ к {{name}}.',
  serverOwner: 'Вы добавили этот сервер в свой аккаунт Rox.',
  serverAccess:
    'Что могут инструменты сервера, решает сам сервер. Агенты могут их вызывать, поэтому оставляйте только те серверы, которым доверяете.',
  serverSync:
    'В фоне ничего не синхронизируется: агенты обращаются к серверу, когда это нужно.',
  serverDisconnect:
    'Сервер исчезнет из вашего списка, а агенты потеряют его инструменты.',
  roxMcpAccess:
    'ИИ-приложение работает в вашем пространстве Rox от вашего имени после того, как вы это разрешите.',
  localAgentsAccess:
    'Агенты работают на компьютере, который вы свяжете с Rox, и используют установленные на нём инструменты для кода.',
  localAgentsSync: 'Каждая сессия передаётся в Rox, пока она идёт.',

  slackLoadingConnection: 'Проверка подключения Slack',
  slackLoadingChannels: 'Загрузка каналов Slack',
  slackImportTitle: 'Импорт каналов без истории',
  slackImportDescription:
    'Скопируйте в Rox названия общедоступных каналов и найденных участников команды. Сообщения останутся в Slack, каналы не синхронизируются.',
  slackImportConnectHint:
    'Подключите аккаунт Slack, чтобы выбрать каналы. Права администратора Slack не нужны, но рабочая область может потребовать одобрить приложение.',
  slackConnectFailed: 'Не удалось подключить Slack. Попробуйте ещё раз.',
  slackConnecting: 'Подключение Slack…',
  slackConnectToContinue: 'Подключить Slack и продолжить',
  slackCardTitle: 'Импорт каналов',
  slackCardDescription:
    'Создаёт в Rox каналы с названиями из Slack и участниками, которые есть в вашей команде. Сообщения не импортируются.',
  slackRefresh: 'Обновить',
  slackFindChannels: 'Найти каналы',
  slackProgressFailed: 'Не удалось загрузить ход импорта из Slack.',
  slackDiscoveryFailed: 'Не удалось найти каналы Slack.',
  findSlackChannelsFailed: 'Не удалось найти каналы Slack',
  importSlackChannelsFailed: 'Не удалось импортировать каналы Slack',
  slackSearchChannels: 'Поиск каналов',
  slackShowArchived: 'Показывать архивные',
  slackSelectAllVisible: 'Выбрать все видимые',
  slackSelected: {
    one: 'Выбрано: {{count}}. Фильтр не сбрасывает выбор.',
    few: 'Выбрано: {{count}}. Фильтр не сбрасывает выбор.',
    many: 'Выбрано: {{count}}. Фильтр не сбрасывает выбор.',
    other: 'Выбрано: {{count}}. Фильтр не сбрасывает выбор.',
  },
  slackChannelsLabel: 'Каналы Slack',
  slackNoMatchingChannels: 'Подходящих каналов нет.',
  slackNoPublicChannels: 'Общедоступных каналов не найдено',
  slackImportCount: {
    one: 'Импортировать {{count}} канал',
    few: 'Импортировать {{count}} канала',
    many: 'Импортировать {{count}} каналов',
    other: 'Импортировать {{count}} канала',
  },
  slackPrivateNotImported:
    'Закрытые каналы и личные сообщения пока не импортируются.',
  slackSelectChannel: 'Выбрать {{name}}',
  slackArchived: 'В архиве',
  slackImporting: 'Импорт…',
  slackImported: 'Импортирован',
  slackImportedByTeammate: 'Импортирован участником команды',
  slackOpenImported: 'Открыть импортированный канал {{name}}',
  slackCheckingMembers: 'Проверка участников…',
  slackMembersNotChecked: 'Участники ещё не проверены',
  slackMembersOnTeam: {
    one: '{{count}} участник есть в вашей команде',
    few: '{{count}} участника есть в вашей команде',
    many: '{{count}} участников есть в вашей команде',
    other: '{{count}} участника есть в вашей команде',
  },
  slackMembersOfTotal: {
    one: 'В вашей команде: {{count}} из {{total}}',
    few: 'В вашей команде: {{count}} из {{total}}',
    many: 'В вашей команде: {{count}} из {{total}}',
    other: 'В вашей команде: {{count}} из {{total}}',
  },
  slackRunNone: 'Найдите общедоступные каналы Slack для импорта.',
  slackRunRunning: 'Поиск каналов и проверка участников…',
  slackRunReady: 'Каналы готовы к импорту',
  slackRunFailed: 'Не удалось найти каналы',
  slackRunImporting: 'Импорт каналов…',
  slackRunCompleted: 'Импорт завершён',

  categoryEmail: 'Почта',
  categoryCalendar: 'Календарь',
  categoryCode: 'Код',
  categoryTasks: 'Задачи',
  categoryDocs: 'Документы',
  categoryChat: 'Чаты',
  categoryMeetings: 'Встречи',
  categoryAgentTools: 'Инструменты агентов',
  categoryAiApps: 'ИИ-приложения',
  categoryCustomMcp: 'Свой MCP-сервер',
  serverDescription:
    'MCP-сервер, который вы добавили. Агенты вызывают его инструменты, когда вы их попросите.',
  roxAi: 'ИИ в Rox',
  aboutConnection: 'Об этом подключении',

  previousAppsNotice:
    'Подключите заново приложения из прежней настройки в разделе «Настройки → Интеграции»: {{apps}}.',
  previousAppsTitle: 'Приложения из прежней настройки',
  previousAppsReauthTitle: {
    one: 'Нужно заново подключить {{count}} приложение',
    few: 'Нужно заново подключить {{count}} приложения',
    many: 'Нужно заново подключить {{count}} приложений',
    other: 'Нужно заново подключить {{count}} приложения',
  },
  previousAppsEmailTitle: 'Настройте почту и календарь заново',
  reauthenticate: 'Подключить заново',
  reauthenticateNamed: 'Подключить {{app}} заново',
  previousAppsUnavailable: 'Больше недоступно в Rox',
  previousAppsUseEmail: 'Открыть «Настройки → Почта»',
  previousAppsDismiss: 'Скрыть',
  previousAppsDismissTitle: 'Скрыть этот список?',
  previousAppsDismissBody:
    'Он больше не появится. Любое приложение по-прежнему можно подключить в разделе «Интеграции».',
  previousAppsDismissConfirm: 'Скрыть',
  previousAppsDismissFailed: 'Не удалось скрыть список',
  connectUnavailable:
    'Сейчас {{name}} подключить нельзя. Попробуйте через несколько минут.',
  connectMisconfigured:
    'Сейчас {{name}} подключить нельзя. Мы уже разбираемся.',
  connectAgain: '{{name}} не подключено. Попробуйте подключить ещё раз.',
  connectOAuthNotSupported:
    '{{name}} не поддерживает вход через OAuth. Укажите API-ключ.',
  noticeOutage: 'Сейчас в {{app}} сбои. Вызовы могут не проходить.',
  noticeUpgradeAvailable:
    'Доступно новое подключение {{app}}. Подключите заново, чтобы всё продолжило работать.',
  noticeMustReconnect:
    'Подключите {{app}} заново, чтобы продолжить пользоваться.',
  noticeUnavailable: 'Сейчас {{app}} подключить нельзя.',
  statusUnavailable: 'Недоступно',
  statusTemporarilyUnavailable: 'Временно недоступно',
  servedBy: 'Поставщик подключения: {{source}}',
  customSource: 'Свой сервер',
  thirdPartyTitle: 'Подключением управляет сторонний сервис ({{party}})',
  thirdPartyStoredBody:
    'Подключение {{app}} и доступ к нему хранит и обрабатывает {{party}}, а не Rox.',
  customTitle: 'Свой сервер',
  customBody:
    'Вы добавили этот сервер сами. Подключение {{app}} идёт напрямую к {{party}}, минуя Rox.',
  connectThirdPartyTitle: 'Подключить {{app}}',
  connectThirdPartyContinue: 'Продолжить',
  githubPullRequests: 'Запросы на слияние',
  githubPullRequestClick: 'При нажатии на запрос на слияние GitHub',
  githubPullRequestClickDescription:
    'Выберите, где открывать запросы на слияние: в Rox или сразу на GitHub.',
  githubPullRequestOpenInMacro: 'Открывать в Rox',
  githubPullRequestOpenOnGithub: 'Открывать на GitHub',
  disconnectGithubFailed: 'Не удалось отключить GitHub',
  updateApiKeyFailed: 'Не удалось обновить API-ключ',
  apiKeyUpdated: 'API-ключ обновлён',
  thirdPartySource: 'Сторонний сервис',
  kindMcpTitle: 'Агенты работают с ним через MCP-сервер',
  kindApiTitle: 'Агенты работают с ним через API приложения',
  columnProvider: 'Поставщик',
  kindApi: 'API приложения',
  catalogIncomplete:
    'Часть приложений сейчас показать нельзя. Попробуйте позже.',

  authentication: 'Способ входа',
  authApiKey: 'API-ключ',
  authOAuthHint: 'Войдите через OAuth после добавления сервера.',
  authApiKeyHint:
    'По умолчанию передаётся как «Authorization: Bearer». Хранится в зашифрованном виде.',
  customHeader: 'Свой заголовок (необязательно)',
  headerName: 'Название заголовка',
  headerNameHint: 'Оставьте пустым, чтобы передавать «Authorization: Bearer».',
  setApiKey: 'Указать API-ключ',
  updateApiKey: 'Обновить API-ключ',
  setApiKeyHint: 'Вход в {{name}} по постоянному API-ключу вместо OAuth.',
  updateApiKeyHint:
    'Введите новый API-ключ для {{name}}. Текущий ключ не показывается.',
  whatsappOwner:
    'Ваш личный WhatsApp. Подключение принадлежит вашему аккаунту Rox, одновременно можно подключить один WhatsApp.',
  whatsappAccess:
    'Rox подключается как связанное устройство, как WhatsApp Web, и не использует API WhatsApp для бизнеса. Rox хранит список чатов и имена контактов, чтобы вы могли выбрать. Сообщения сохраняются только из добавленных чатов, а отправка идёт с вашего номера. WhatsApp может завершить сеанс связанного устройства.',
  whatsappSync:
    'Новые сообщения добавленных чатов приходят, пока WhatsApp подключён. Остановить синхронизацию отдельного чата можно в его сведениях. Исчезающие и одноразовые сообщения из добавленных чатов остаются в Rox.',
  whatsappHistory:
    'Прежние сообщения копируются, только когда вы сами запустите импорт в Rox: до 500 сообщений или за 90 дней на чат. Их передаёт телефон, поэтому WhatsApp на нём должен быть открыт.',
  whatsappDisconnect:
    'Rox перестанет получать и отправлять сообщения. Чаты, уже добавленные в Rox, их история и выданный другим доступ сохранятся.',
};
