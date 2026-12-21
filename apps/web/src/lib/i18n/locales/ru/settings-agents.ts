export default {
  title: 'Агенты',
  description:
    'Собственные помощники со своим именем, инструкциями, моделью и средой выполнения.',
  yourAgents: 'Ваши агенты',
  yourAgentsDescription: 'Общие для команды или личные.',
  addAgent: 'Добавить агента',
  loadingAgents: 'Загрузка агентов…',
  loadAgentsFailed:
    'Не удалось загрузить ваших агентов. Попробуйте обновить страницу.',
  createFailed: 'Не удалось создать агента',
  updateFailed: 'Не удалось обновить агента',
  deleted: 'Агент удалён',
  deleteFailed: 'Не удалось удалить агента',
  sharePrivate: 'Личный',
  shareTeam: 'Команда',
  inMacro: 'В Rox',
  inCursor: 'В Cursor',
  onYourMachineNamed: 'На вашем компьютере · {{machine}}',
  disconnectedMachine: 'Отключённый компьютер',
  teamMachine: 'Компьютер команды',
  offline: 'Не в сети',
  allChannels: 'Все каналы',
  selectedChannels: {
    one: '{{count}} выбранный канал',
    few: '{{count}} выбранных канала',
    many: '{{count}} выбранных каналов',
    other: '{{count}} выбранного канала',
  },
  message: 'Написать',
  messageAgent: 'Написать агенту «{{name}}»',
  editAgentNamed: 'Изменить агента «{{name}}»',
  deleteAgentNamed: 'Удалить агента «{{name}}»',
  avatarOf: 'Аватар: {{name}}',
  deleteTitle: 'Удалить агента «{{name}}»?',
  deleteDescription:
    'Агент будет удалён из всех каналов, а его настройки — безвозвратно удалены. Это действие нельзя отменить.',
  deleting: 'Удаление…',
  deleteAgent: 'Удалить агента',
  modelUnavailable: '{{model}} (недоступна)',
  savedModelUnavailable: '{{model}} (сохранена, недоступна)',
  codingAgent: 'Агент для кода',
  chatAgent: 'Агент для чата',
  channelCount: {
    one: '{{count}} канал',
    few: '{{count}} канала',
    many: '{{count}} каналов',
    other: '{{count}} канала',
  },
  yourConnectedApps: 'Ваши подключённые приложения',
  selectedApps: {
    one: '{{count}} выбранное приложение',
    few: '{{count}} выбранных приложения',
    many: '{{count}} выбранных приложений',
    other: '{{count}} выбранного приложения',
  },
  model: 'Модель',
  modelDiscoveryUnavailable: 'Обнаружение моделей недоступно',
  loadingModels: 'Загрузка моделей…',
  defaultModel: 'Модель по умолчанию',
  loadModelsFailed: 'Не удалось загрузить модели для компьютера «{{machine}}».',
  loadModelsFailedThisMachine:
    'Не удалось загрузить модели для этого компьютера.',
  retryModels: 'Повторить загрузку моделей для «{{machine}}»',
  retryModelsThisMachine: 'Повторить загрузку моделей для этого компьютера',
  modelSelectionUnsupported: 'Этот компьютер не поддерживает выбор модели.',
  noModels: 'Этот компьютер не вернул ни одной модели.',
  apiKeyPlanLockedSaved:
    'API-ключи агентов доступны на тарифах Premium и Max. До перехода на старший тариф этот агент работает за счёт лимита Rox.',
  apiKeyPlanLocked: 'API-ключи агентов доступны на тарифах Premium и Max.',
  apiKeyOtherProvider:
    'Сохранённый ключ {{provider}} не используется с этой моделью.',
  apiKeyBills:
    'Расход этого агента списывается с вашего аккаунта {{provider}} вместо Rox. Оставьте поле пустым, чтобы работать через Rox.',
  apiKeyLabel: 'API-ключ {{provider}}',
  optional: '· Необязательно',
  apiKeyOffer: 'Работает за счёт лимита Rox, если ключ не указан.',
  addKey: 'Добавить ключ',
  cancelApiKey: 'Отменить добавление ключа API',
  remove: 'Удалить',
  apiKeyNotSaved: 'Агент сохранён, но не его API-ключ: {{reason}}',
  apiKeyNotSavedUnknown:
    'Агент сохранён, но не его API-ключ: что-то пошло не так',
  uploadAvatarFailed: 'Не удалось загрузить аватар',
  editAgent: 'Редактировать агента',
  newAgent: 'Новый агент',
  editorDescription:
    'Задайте имя, опишите задачу и выберите, где агент будет работать.',
  profile: 'Профиль',
  profileDescription: 'Как этот агент отображается в каналах и упоминаниях.',
  uploadAvatar: 'Загрузить аватар',
  draftName: 'Агент',
  avatar: 'Аватар',
  avatarHint: 'Необязательно · лучше всего подходят квадратные изображения',
  uploading: 'Загрузка…',
  upload: 'Загрузить',
  name: 'Имя',
  namePlaceholder: 'Охотник за багами',
  tag: '@тег',
  tagPlaceholder: 'bug-fixer',
  instructions: 'Инструкции',
  instructionsDescription:
    'Инструкции, которые агент получает в начале каждой переписки.',
  instructionsPlaceholder:
    'Опишите роль агента, как он должен работать и как выглядит хороший результат…',
  whereItRuns: 'Где работает',
  whereItRunsDescription: 'Выберите, где этот агент выполняет задачи.',
  inMacroDescription:
    'Быстрый встроенный вариант. Использует инструменты Rox и ваши подключённые приложения.',
  inCursorDescription:
    'Работает как облачный агент Cursor Cloud по вашему тарифу Cursor.',
  inCursorConnectFirst:
    'Сначала подключите Cursor. Работает как облачный агент Cursor Cloud по вашему тарифу Cursor.',
  connectCursor: 'Подключить Cursor',
  connect: 'Подключить',
  onYourMachine: 'На вашем компьютере',
  onYourMachineDescription:
    'Ваш собственный агент на вашем компьютере. Локальный Claude Code, Codex или другая среда через roxd.',
  setUpYourMachine: 'Настроить свой компьютер',
  setUp: 'Настроить',
  machine: 'Компьютер',
  unusedSavedKey:
    'У этого агента есть сохранённый API-ключ {{provider}}, который здесь не используется.',
  removeKey: 'Удалить ключ',
  whoCanUseIt: 'Кто может использовать',
  whoCanUseItDescription:
    'Личные агенты доступны только вам. Командные работают в общих каналах.',
  share: 'Доступ',
  privateDescription:
    'Использовать и настраивать этого агента можете только вы.',
  privateCreatorOnly: 'Сделать агента личным может только его создатель.',
  teamDescription:
    'Ваша команда может использовать этого агента в общих каналах.',
  teamNeedsTeam:
    'Создайте команду или присоединитесь к ней, чтобы делиться агентами.',
  teamNeedsOwner:
    'Для командных агентов нужен владелец команды. Создайте команду или присоединитесь к ней в настройках команды, чтобы включить этот параметр.',
  advanced: 'Дополнительно',
  hide: 'Скрыть',
  show: 'Показать',
  answeringAMention: 'Ответ на упоминание',
  codingAgentDescription:
    'Публикует интерактивную карточку, которую можно открыть в живой сессии и наблюдать за работой агента в репозитории.',
  chatAgentDescription:
    'Отвечает в ветке так же, как человек — например, как @macro.',
  permissionRequests: 'Запросы разрешений',
  alwaysPrompt: 'Всегда спрашивать',
  alwaysPromptDescription:
    'Редакторы сессии одобряют или отклоняют каждый запрос разрешения.',
  machineRequiresPrompts:
    'Этот компьютер требует подтверждения разрешений. Включите «Не спрашивать перед действиями» в его параметрах в разделе настроек «Компьютеры».',
  alwaysBypass: 'Всегда разрешать',
  alwaysBypassDescription: 'Одобрять вызовы инструментов без подтверждения.',
  connections: 'Подключения',
  connectionsDescription:
    'Какие подключённые приложения (инструменты MCP) может использовать этот агент.',
  useMyConnectedApps: 'Использовать мои подключённые приложения',
  useMyConnectedAppsDescription:
    'Агент использует те приложения, которые подключены у запускающего его пользователя.',
  specificApps: 'Выбранные приложения',
  specificAppsDescription:
    'Выберите приложения из каталога. Каждый участник подключает свой аккаунт.',
  connectionsArePersonal:
    'Подключения личные. Участники команды, использующие этого агента, подключают эти приложения в разделе «Агенты → Подключения»; индикаторы здесь показывают только ваши подключения.',
  channels: 'Каналы',
  channelsDescription:
    'Выберите, доступен ли этот агент везде или только в определённых каналах.',
  allChannelsDescription: 'Агента можно упоминать в любом канале, как @macro.',
  specificChannels: 'Выбранные каналы',
  specificChannelsDescription:
    'Использовать этого агента смогут только участники выбранных каналов.',
  saving: 'Сохранение…',
  creating: 'Создание…',
  saveChanges: 'Сохранить изменения',
  createAgent: 'Создать агента',
  mcpServerTitle: 'Сервер MCP Rox',
  mcpServerDescription:
    'Подключите другие агенты и инструменты к рабочему пространству Rox.',
  mcpConnectClient: 'Подключение клиента',
  mcpCopy: 'Копировать',
  mcpClaudeWebHint:
    'Настройки → Подключения → Добавить пользовательское подключение',
  mcpChatGptWebHint:
    'Настройки → Приложения → Дополнительные настройки → включите режим разработчика, затем выберите «Создать приложение».',
};
