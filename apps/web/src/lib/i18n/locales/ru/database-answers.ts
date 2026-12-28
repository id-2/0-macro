export default {
  databaseAnswer: 'Ответ из базы данных',
  database: 'База данных',
  details: 'Подробности',
  closeDatabaseAnswer: 'Закрыть ответ из базы данных',
  answerTitle: 'Название ответа',
  doubleClickToRename: 'Нажмите дважды, чтобы переименовать',
  titleDoubleClickToRename: '{{title}} · Нажмите дважды, чтобы переименовать',
  resizeDatabaseAnswer: 'Изменить размер карточки ответа',
  loadingAnswer: 'Загрузка ответа',
  loadingAnswerValue: 'Загрузка ответа…',
  answerUnavailable: 'Ответ недоступен',
  recordCount: {
    one: '{{count}} запись',
    few: '{{count}} записи',
    many: '{{count}} записей',
    other: '{{count}} записи',
  },

  questionResults: 'Результаты запроса',
  partialAnswer:
    'Неполный ответ: {{tables}} превысили лимит данных. Итоги могут быть неточными.',
  noMatchingRecords:
    'Подходящих записей нет. Попробуйте сформулировать вопрос шире.',
  showingFirstResults: 'Показано 100 из {{count}} результатов',
  viewData: 'Показать данные',
  empty: 'Пусто',
  true: 'Истина',
  false: 'Ложь',
  unknownOption: 'Неизвестный вариант',

  peopleCount: {
    one: '{{count}} человек',
    few: '{{count}} человека',
    many: '{{count}} человек',
    other: '{{count}} человека',
  },
  documentCount: {
    one: '{{count}} документ',
    few: '{{count}} документа',
    many: '{{count}} документов',
    other: '{{count}} документа',
  },
  taskCount: {
    one: '{{count}} задача',
    few: '{{count}} задачи',
    many: '{{count}} задач',
    other: '{{count}} задачи',
  },
  channelCount: {
    one: '{{count}} канал',
    few: '{{count}} канала',
    many: '{{count}} каналов',
    other: '{{count}} канала',
  },
  projectCount: {
    one: '{{count}} проект',
    few: '{{count}} проекта',
    many: '{{count}} проектов',
    other: '{{count}} проекта',
  },
  chatCount: {
    one: '{{count}} чат',
    few: '{{count}} чата',
    many: '{{count}} чатов',
    other: '{{count}} чата',
  },
  emailCount: {
    one: '{{count}} письмо',
    few: '{{count}} письма',
    many: '{{count}} писем',
    other: '{{count}} письма',
  },
  companyCount: {
    one: '{{count}} компания',
    few: '{{count}} компании',
    many: '{{count}} компаний',
    other: '{{count}} компании',
  },
  contactCount: {
    one: '{{count}} контакт',
    few: '{{count}} контакта',
    many: '{{count}} контактов',
    other: '{{count}} контакта',
  },
  callCount: {
    one: '{{count}} звонок',
    few: '{{count}} звонка',
    many: '{{count}} звонков',
    other: '{{count}} звонка',
  },
  eventCount: {
    one: '{{count}} событие',
    few: '{{count}} события',
    many: '{{count}} событий',
    other: '{{count}} события',
  },
  linkedRecordCount: {
    one: '{{count}} связанная запись',
    few: '{{count}} связанные записи',
    many: '{{count}} связанных записей',
    other: '{{count}} связанной записи',
  },
  itemCount: {
    one: '{{count}} элемент',
    few: '{{count}} элемента',
    many: '{{count}} элементов',
    other: '{{count}} элемента',
  },

  chartTitle: '{{values}} по «{{label}}»',
  chartTitleSplit: '{{values}} по «{{label}}» и «{{split}}»',
  chartOther: 'Другое',
  chartOtherTip: {
    one: 'Другое ({{count}} категория)',
    few: 'Другое ({{count}} категории)',
    many: 'Другое ({{count}} категорий)',
    other: 'Другое ({{count}} категории)',
  },
  chartMoreValues: {
    one: '+{{count}} ещё',
    few: '+{{count}} ещё',
    many: '+{{count}} ещё',
    other: '+{{count}} ещё',
  },
  chartOmitted: {
    one: '{{count}} запись без значения «{{column}}» не показана.',
    few: '{{count}} записи без значения «{{column}}» не показаны.',
    many: '{{count}} записей без значения «{{column}}» не показаны.',
    other: '{{count}} записи без значения «{{column}}» не показаны.',
  },
  chartNeedsColumns:
    'Для диаграммы нужен столбец с подписями и числовой столбец.',
  chartNoRecords: 'Нет подходящих записей для построения диаграммы.',
  chartColumnsUnavailable:
    'Столбцы этой диаграммы недоступны. Обновите вопрос или откройте таблицу результатов.',
  chartTooManyCategories:
    'В результате более 20 категорий. Выберите столбчатую диаграмму или запросите меньше групп.',
  chartTooManyPoints:
    'В результате более 300 точек. Запросите сводку или более короткий период.',
  chartNeedsNumbers:
    'Для диаграммы нужны числовые значения. Откройте таблицу или запросите числовую сводку.',
  chartNoNumbers: 'Нет числовых значений для построения диаграммы.',
  pieNeedsOneSeries:
    'Для круговой диаграммы нужен один ряд неотрицательных значений. Для сравнения выберите столбчатую диаграмму.',
  pieNeedsPositive:
    'Для круговой диаграммы нужно хотя бы одно значение больше нуля.',
  chartFailed: 'Не удалось загрузить диаграмму. Посмотрите данные ниже.',
  chartTooManyGroups:
    'Диаграмма разбивается более чем на {{max}} групп. Запросите меньше групп или откройте таблицу.',

  databaseQuestion: 'Вопрос к базе данных',
  findingAnswer: 'Ищем ответ…',
  viewSql: 'Показать SQL',
  refresh: 'Обновить',

  askLabel: 'Что вы хотите узнать?',
  askYourDatabase: 'Вопрос к вашей базе данных',
  askPlaceholder: 'Спросите что угодно о своих данных…',
  ask: 'Спросить',
  updateAnswer: 'Обновить ответ',
  regenerate: 'Сформировать заново',
  saving: 'Сохранение…',
  thinking: 'Думаю…',
  findingAnswerShort: 'Поиск ответа…',
  sql: 'SQL',
  hideSql: 'Скрыть SQL',
  querySql: 'SQL запроса',
  sqlHint: 'SQL только для чтения · ⌘ / Ctrl + Enter, чтобы выполнить',
  runSql: 'Выполнить SQL',
  chooseAvailableDatabase:
    'Чтобы обновить ответ, выберите доступную базу данных.',
  undo: 'Отменить',
  technicalDetails: 'Технические подробности',
  answer: 'Ответ',
  displayAnswerAs: 'Показать ответ как',
  inlineAnswer: 'Ответ в строке',
  resultTable: 'Таблица результатов',
  updating: 'Обновление…',
  sourceChanged: 'Источник изменён · обновите ответ',
  questionChanged: 'Вопрос изменён · обновите ответ',
  sqlChanged: 'SQL изменён · выполните SQL',
  previousAnswer: 'Предыдущий ответ',
  refreshAnswer: 'Обновить ответ',
  edit: 'Изменить',
  insert: 'Вставить',
  saveChanges: 'Сохранить изменения',
  savingQuestion: 'Сохранение вопроса…',
  loadingQuestion: 'Загрузка вопроса',
  questionLoadFailed: 'Не удалось загрузить этот вопрос.',
  retry: 'Повторить',
  loadingSql: 'Загрузка SQL',
  sqlUnavailable: 'SQL недоступен',
  databaseOpenFailed:
    'Не удалось открыть эту базу данных. Выберите «Автоматически» или другой источник.',

  exampleCustomers: 'Покажи клиентов из базы клиентов, начиная с самых давних',
  exampleTickets: 'Покажи открытые обращения, сгруппированные по приоритету',
  exampleRevenue: 'Построй диаграмму выручки по месяцам',
  exampleCount: 'Сколько записей в «{{table}}»?',
  exampleShow: 'Покажи «{{table}}»',
  exampleChart: 'Построй диаграмму «{{table}}» по «{{column}}»',
  exampleOrdered: 'Покажи «{{table}}» с сортировкой по «{{column}}»',

  automatic: 'Автоматически',
  aiChooses: 'Выбирает ИИ',
  letAiChoose: 'Базу данных выберет ИИ',
  databaseUnavailable: 'База данных недоступна',
  allTables: '{{name}} · Все таблицы',
  chosenAutomatically: '{{name}} · Выбрана автоматически',

  databaseNamed: 'База данных: {{name}}',
  databaseNamedAutomatic: 'База данных: {{name}} (автоматически)',
  chooseDatabase: 'Выбор базы данных',
  searchDatabases: 'Поиск баз данных',
  findDatabase: 'Найти базу данных…',
  databases: 'Базы данных',
  loadingDatabases: 'Загрузка баз данных',
  noDatabasesFound: 'Базы данных не найдены',

  displayResults: 'Вид результатов из базы данных',
  rowCount: {
    one: '{{count}} строка',
    few: '{{count}} строки',
    many: '{{count}} строк',
    other: '{{count}} строки',
  },
  table: 'Таблица',
  barChart: 'Столбчатая диаграмма',
  lineChart: 'Линейный график',
  pieChart: 'Круговая диаграмма',
  areaChart: 'Диаграмма с областями',
  scatterChart: 'Точечная диаграмма',

  chartLabel: '{{title}}. {{kind}}.',

  uncomputed: 'Не удалось вычислить ответ. Попробуйте спросить ещё раз.',
  uncomputedNarrower:
    'Не удалось вычислить ответ. Задайте более узкий вопрос или обновите ответ.',
  unknownColumn: 'Не удалось вычислить ответ: столбца «{{name}}» больше нет.',
  unknownTable: 'Не удалось вычислить ответ: таблицы «{{name}}» больше нет.',
  ambiguousTable:
    'Не удалось вычислить ответ: таблица «{{name}}» есть в нескольких базах данных.',
  notAnOption:
    'Не удалось вычислить ответ: в столбце «{{column}}» нет варианта «{{label}}».',
  typeMismatch:
    'Не удалось вычислить ответ: в столбце «{{column}}» хранятся значения типа «{{kind}}», они не подходят к этому вопросу.',
  unsupportedUse:
    'Не удалось вычислить ответ: столбец «{{column}}» нельзя использовать таким образом.',

  kindText: 'текст',
  kindLink: 'ссылка',
  kindNumber: 'число',
  kindCheckbox: 'флажок',
  kindDate: 'дата',
  kindDateRange: 'период',
  kindSelect: 'выбор из списка',
  kindEntity: 'связанный объект',
  readOnlyTable:
    'Вопросы только читают доступные вам данные. Изменяйте записи в таблице или на доске.',
  tooManyRecords: 'Под этот запрос подходит слишком много записей. Сузьте его.',
  cancelled: 'Запрос отменён. Попробуйте спросить ещё раз.',
  offline: 'Не удалось получить данные. Проверьте подключение.',
  tryAgain: 'При обращении к данным произошла ошибка. Попробуйте ещё раз.',
  accessChanged:
    'Аккаунт или доступ изменился. Откройте ответ заново, чтобы продолжить.',
  readOnlySql:
    'Вопросы только читают данные. Начните с SELECT или задайте вопрос выше.',
  readOnly: 'Вопросы только читают данные. Задайте вопрос о них выше.',
  questionGone: 'Этого сохранённого вопроса больше нет.',
  sqlTooLong:
    'SQL этого вопроса слишком длинный, его нельзя сохранить. Сократите его и попробуйте ещё раз.',
  questionTooLong:
    'Вопрос слишком длинный, его нельзя сохранить. Задайте более короткий.',
  tableGone:
    'Эта таблица больше недоступна. Выберите базу данных и обновите вопрос.',
  chooseTable: 'Прежде чем задать вопрос, выберите доступную таблицу.',
  otherDatabase:
    'Этот ответ использует другую базу данных. Выберите «Автоматически» или смените источник и спросите ещё раз.',
  unverifiedSource: 'Не удалось проверить источник ответа. Попробуйте ещё раз.',
  ambiguousSource:
    'Этот ответ использует несколько баз данных. Выберите ту, к которой он относится, и спросите ещё раз.',
  assistantFailed: 'ИИ не смог ответить на этот вопрос. Попробуйте ещё раз.',
  recordOpenFailed: 'Не удалось открыть эту запись.',
  incompleteQuestion: 'ИИ вернул неполный вопрос. Попробуйте ещё раз.',
  unanswerable: 'Задайте вопрос о свойствах этой базы данных.',
  askAboutData:
    'Задайте вопрос о своих данных. Чтобы внести изменения, используйте таблицу или доску.',
  unsupportedDisplay:
    'ИИ выбрал неподдерживаемый вид ответа. Попробуйте ещё раз.',
  incompleteChart:
    'ИИ вернул неполные настройки диаграммы. Попробуйте ещё раз.',
};
