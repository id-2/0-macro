export default {
  loadingSlackImport: 'Загрузка импорта из Slack',
  bringSlackToRox: 'Перенесите Slack в Rox',
  importFromSlack: 'Импорт из Slack',
  chooseHowToStart: 'Выберите способ начать.',
  uploadSlackExportDescription:
    'Загрузите экспорт Slack, чтобы перенести историю переписки.',
  importWithHistory: 'Импортировать историю',
  recommended: 'Рекомендуется',
  slackHistoryImportDetails:
    'Каналы, сообщения и ветки. Требуется экспорт от администратора Slack.',
  loadingImportSettings: 'Загрузка настроек импорта',
  importProgressRefreshFailed:
    'Не удалось обновить ход импорта. Импорты, уже запущенные на сервере, продолжатся.',
  options: 'Параметры',
  includeMessageHistory: 'Включить историю сообщений',
  messageHistoryDetails:
    'Сообщения, ветки и реакции. Файлы и вложения не импортируются.',
  teamSource: 'Источник команды',
  archiveSource: 'Источник архива',
  members: 'Участники',
  membersMatchedByEmail: 'найдены по электронной почте',
  membersAttributedBySlackName: 'сопоставлены по имени в Slack',
  slackExportBelongsToTeam:
    'Этот экспорт относится к рабочей области Slack моей команды.',
  oneSlackWorkspacePerTeam:
    'Команда может импортировать данные только из одной рабочей области Slack.',
  howImportsWork: 'Как работает импорт',
  importsWorkDetails:
    'Загружаются только выбранные беседы. Не закрывайте страницу, пока загрузка не завершится. Зашифрованные архивы, архивы из нескольких частей и ZIP64 не поддерживаются.',
  importsPrivacyDetails:
    'Общедоступные каналы Slack станут каналами команды с явным списком участников, а не общедоступными для всех. Имена существующих каналов, роли и история участников сохранятся. Участниками каналов могут стать внешние адреса электронной почты; для личной переписки нужны два разных участника с адресами электронной почты, и вы не добавитесь третьим.',
  refreshProgress: 'Обновить ход выполнения',
  archive: 'Архив',
  slackExportZip: 'ZIP-архив Slack',
  dropSlackExportZip: 'Перетащите ZIP-архив Slack сюда',
  readingArchive: 'Чтение архива…',
  chooseZipFile: 'Выбрать ZIP-файл',
  slackExportOwnerRequirement:
    'Экспорт должен предоставить владелец или администратор рабочей области Slack. Файлы и вложения не включены.',
  howToExportFromSlack: 'Как экспортировать данные из Slack',
  jobHistory: 'История импорта',
  noOlderImports: 'Более старых импортов нет.',
  noImportsForTeam: 'Для этой команды пока нет импортов.',
  conversationSingular: 'беседа',
  conversationsPlural: 'беседы',
  withHistory: 'С историей',
  withoutHistory: 'Без истории',
  newestImports: 'Новые импорты',
  olderImports: 'Старые импорты',
  unknownSlackWorkspace: 'Неизвестно',
  slackSourceNotBound: 'Источник ещё не связан',
  confirmedUnknownWorkspace: 'Ранее подтверждённая неизвестная рабочая область',
  importResultsRefreshFailed:
    'Результаты импорта сохранены, но список каналов не удалось обновить.',
  actionCouldNotBeCompleted: 'Не удалось выполнить действие.',
  cancelProgressNotConfirmed:
    'Отмена не подтверждена. Обновите ход выполнения или повторите отмену.',
  temporaryArchiveCleanupFailed:
    'Не удалось удалить временное хранилище архива.',
  importCreatedTrackingFailed:
    'Импорт создан, но отслеживание выполнения запустить не удалось.',
  archiveUnreadableChooseNewFile:
    'Не удалось прочитать архив. Выберите другой файл.',
  confirmSlackSourceBinding:
    'Подтвердите связь с источником Slack перед импортом.',
  archiveOtherSlackWorkspace: 'Архив относится к другой рабочей области Slack.',
  selectSupportedConversationsWithinLimit:
    'Выберите поддерживаемые беседы в пределах лимита импорта.',
  localFileProtectionFailed: 'Не удалось защитить локальный файл.',
  importReceiptRecoveryFailed:
    'Не удалось восстановить квитанцию задачи. Повторите тот же импорт.',
  finalizationNotConfirmed:
    'Завершение не подтверждено. Повторите попытку или отмените импорт.',
  cancellationNotConfirmed: 'Отмена не подтверждена. Повторите отмену.',
  progressRefreshFailed:
    'Не удалось обновить ход выполнения. Импорт на сервере может продолжаться.',
  slackExport: 'Экспорт Slack',
  slackImportCardDescription:
    'Импортируйте каналы и историю сообщений команды из экспорта Slack в раздел «Каналы».',
  importSlack: 'Импорт из Slack',
  connected: 'Подключено',
  connect: 'Подключить',
  connecting: 'Подключение…',
  importFrom: 'Импорт из',
  import: 'Импортировать',
  conversations: 'Беседы',
  showArchivedConversations: 'Показывать архивные беседы',
  filterConversations: 'Фильтровать беседы',
  selectAllVisibleConversations: 'Выбрать все видимые беседы',
  selected: {
    one: 'Выбрано: {{count}}',
    few: 'Выбрано: {{count}}',
    many: 'Выбрано: {{count}}',
    other: 'Выбрано: {{count}}',
  },
  clearVisibleSelection: 'Снять выбор с видимых',
  noMatchingConversations: 'Подходящих бесед не найдено.',
  filteringDoesNotClearSelection:
    'Фильтрация не сбрасывает выбор. Число сообщений станет известно после импорта.',
  sourceMembers: {
    one: 'Количество участников в источнике: {{count}}',
    few: 'Количество участников в источнике: {{count}}',
    many: 'Количество участников в источнике: {{count}}',
    other: 'Количество участников в источнике: {{count}}',
  },
  archived: 'В архиве',
  unsupportedDirectMessage:
    'Недоступно: для личной переписки нужны ровно два разных участника с адресами электронной почты.',
  publicChannels: 'Общедоступные каналы',
  teamChannels: 'Каналы команды',
  privateChannels: 'Закрытые каналы',
  directMessages: 'Личные сообщения',
  groupDms: 'Групповые личные переписки',
  connectProvider: 'Подключить {{name}}',
  importFromProvider: 'Импортировать из {{name}}',
  createOrImportChannels: 'Создать каналы или импортировать их',
  importSlackChannelsPitch:
    'Импортируйте каналы и участников Slack с историей сообщений или без неё.',
  connectSlackDescription:
    'Подключите Slack, чтобы выбрать каналы с агентом, или загрузите экспорт истории.',
  channels: 'каналы',
  openChannel: 'Открыть канал',
  importProgress: 'Ход импорта',
  progress: 'Выполнение',
  importChannelsWithoutHistory: 'Импортировать каналы без истории',
  importChannelsWithoutHistoryDetails:
    'Скопируйте общедоступные каналы и участников. Права администратора Slack не нужны.',
  closeDialog: 'Закрыть',
  cancelImport: 'Отменить импорт',
  back: 'Назад',
  chooseAnotherArchive: 'Выбрать другой архив',
  importSelectedChannels: 'Импортировать выбранные каналы ({{count}})',
  recoverJobReceipt: 'Восстановить данные импорта',
  finalizeWithSkips: 'Завершить с пропусками',
  recoveredWithoutArchive:
    'Ход импорта восстановлен, но без архива: после перезагрузки страницы загрузка не продолжается. Завершите импорт с пропусками, чтобы обработать уже проверенные беседы, или отмените его и начните новый.',
  previousImports: 'Предыдущие импорты',
  confirmSourceLabel:
    'Подтверждаю, что архив относится к рабочей области Slack этой команды, даже если её не удалось определить.',
  accessTitle: 'Что Rox получит и перенесёт',
  accessReads: 'Прочитает в Slack',
  accessReadsDetails:
    'Список каналов, их названия и описания, участников, их имена и адреса почты.',
  accessCreates: 'Создаст в Rox',
  accessCreatesDetails:
    'Только выбранные вами каналы. До создания вы подтвердите список.',
  accessLeaves: 'Не перенесёт',
  accessLeavesDetails:
    'Историю сообщений, личные сообщения и файлы. История переносится только из экспорта.',
  accessConsent:
    'Точный список разрешений Slack покажет перед подключением. Само подключение импорт не запускает.',
  slackHandoffInput: 'Перенеси мои каналы из Slack в Rox.',
  filesHeadline: 'Импорт файлов на Диск',
  filesPitch:
    'Ваши документы и файлы хранятся на Диске. Импортируйте копии из Notion, Google Drive, Dropbox и других сервисов.',
  filesAction: 'Импортировать файлы',
  filesDialogDescription:
    'Подключите приложение, затем выберите вместе с агентом, что перенести на ваш Диск.',
  filesDismiss: 'Скрыть импорт файлов',
  filesAppsLabel: 'Приложения для импорта файлов',
  tasksHeadline: 'Перенесите свои задачи в Rox',
  tasksPitch:
    'Импортируйте задачи из Linear, Jira, Asana, GitHub и других сервисов.',
  tasksAction: 'Импортировать задачи',
  tasksDialogDescription:
    'Подключите приложение, затем выберите вместе с агентом, какие задачи перенести.',
  tasksDismiss: 'Скрыть импорт задач',
  tasksAppsLabel: 'Приложения для импорта задач',
  crmHeadline: 'Перенесите своих клиентов в Rox',
  crmPitch:
    'Импортируйте компании и контакты из HubSpot, Salesforce и других сервисов.',
  crmAction: 'Импортировать клиентов',
  crmDialogDescription:
    'Подключите приложение, и агент перенесёт его компании и контакты в вашу CRM.',
  crmDismiss: 'Скрыть импорт клиентов',
  crmAppsLabel: 'Приложения для импорта клиентов',
  channelsHeadline: 'Создайте или импортируйте каналы',
  channelsPitch:
    'Импортируйте каналы и участников Slack с историей сообщений или без неё.',
  channelsAction: 'Импорт из Slack',
  channelsDialogDescription:
    'Подключите Slack, чтобы выбрать каналы вместе с агентом, или загрузите экспорт, чтобы перенести историю.',
  channelsDismiss: 'Скрыть импорт из Slack',
  channelsAppsLabel: 'Приложения для импорта каналов',
  detailPagesAndWikis: 'Страницы и вики',
  detailDocsPdfsAndFiles: 'Документы, PDF и файлы',
  detailFilesAndFolders: 'Файлы и папки',
  detailSpacesAndPages: 'Пространства и страницы',
  detailIssues: 'Задачи',
  detailTasks: 'Задачи',
  detailCards: 'Карточки',
  detailItems: 'Элементы',
  detailCompaniesContactsAndDeals: 'Компании, контакты и сделки',
  detailCompaniesPeopleAndDeals: 'Компании, люди и сделки',
  detailAccountsAndContacts: 'Аккаунты и контакты',
  detailLeadsAndContacts: 'Лиды и контакты',
  detailRecordsFromABase: 'Записи из базы',
  detailChannels: 'Каналы',
  securityNote: 'Данные шифруются при передаче и хранении.',
  connectNamed: 'Подключить {{name}}',
  importFromNamed: 'Импорт из {{name}}',
  connectFailed: 'Не удалось подключить {{name}}',
};
