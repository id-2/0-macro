export default {
  accessDenied: 'У вас нет доступа к CRM',
  accessDeniedHelp:
    'Попросите администратора или владельца команды восстановить ваш доступ.',
  accessCheckFailed: 'Не удалось проверить ваш доступ к CRM.',
  listLoadFailed: 'Не удалось загрузить этот список.',
  listReloadHelp: 'Попробуйте снова, чтобы перезагрузить представление.',
  tryAgain: 'Повторить попытку',
  memberAccessAlways:
    'У владельцев и администраторов всегда есть доступ к CRM.',
  memberAccessFor: 'Доступ к CRM: {{name}}',
  memberAccess: 'Доступ к CRM',
  memberAccessOff: 'Нет доступа к CRM',
  memberAccessFixed: 'Всегда есть доступ к CRM',
  memberAccessTitle: 'Кто может пользоваться CRM',
  memberAccessLoadFailed:
    'Не удалось загрузить список пользователей с доступом к CRM.',
  memberAccessDescription:
    'Люди без доступа к CRM не видят раздел «Клиенты» и записи CRM. Их собственные настройки отправки писем сохраняются.',
  policyChange: 'Изменить',
  policyRules: 'Правила доступа',
  policyEdit: 'Редактировать JSON',
  policySetup: 'Настроить правила',
  policyChoices: 'Используйте цепочки, людей, адреса, домены или компании.',
  policySelected: 'Основной ящик · По правилам',
  policyAll: 'Основной ящик · Вся подходящая почта',
  policyOff: 'Основной ящик · Доступ отключён',
  policyRuleDescription:
    'Цепочка включается, если срабатывает хотя бы одно правило. Приватные цепочки и заблокированные домены имеют приоритет.',
  policyDomain: 'Домен',
  policyAddress: 'Адрес',
  policyContact: 'Человек',
  policyCompany: 'Компания',
  policyThread: 'Цепочка',
  policyDomainDescription: 'Этот домен и его поддомены',
  policyContactDescription: 'Все адреса, указанные сейчас у этого контакта',
  policyCompanyDescription:
    'Только текущие домены компании. Людей добавляйте через правила для контактов.',
  policyThreadDescription: 'Эта цепочка в вашем основном почтовом ящике',
  policyUnavailableRecord:
    'Название записи недоступно. Сохранённое правило сохраняется.',
  policyEmpty: 'Правил нет. Пустой список правил не включает ни одного письма.',
  policyHistory: 'История',
  policyPreview: 'Предпросмотр количества',
  policyRecordsRemain:
    'Изменение или остановка доступа скрывает ваши неподходящие копии писем. При остановке вы можете удалить компании и людей, добавленных только вашим ящиком; всё остальное остаётся. Подходящая копия участника команды всё ещё может оставаться видимой.',
  policyEffect:
    'Совпадение по человеку или домену открывает доступ ко всей цепочке, включая прошлые и будущие письма. Правила для людей и компаний следуют за их текущими адресами и доменами. Ваши исключения действуют всегда.',
  policyEditorTitle: 'Редактировать правила доступа',
  policyEditorDescription:
    'Замените правила доступа с помощью JSON. Ваш агент также может управлять ими за вас.',
  policyDefinition: 'Описание правил',
  policyFormatHelp:
    'Используйте правила типов thread, address, contact, domain и company. Для людей, компаний и цепочек указывайте ID их записей.',
  policyJsonLabel: 'JSON правил доступа',
  policyFormat: 'Формат правил',
  policyWhenSaved: 'При сохранении',
  policySaveEffect:
    'Сохранение проверяет и заменяет активные правила и запускает отправку подходящих писем. Предпросмотр необязателен.',
  policySave: 'Сохранить и открыть доступ',
  policySaving: 'Проверка и сохранение…',
  policySaved: 'Правила сохранены. Подходящие письма теперь доступны команде.',
  policyInvalidJson:
    'Проверьте JSON. Укажите schema_version: 1 и список include.',
  policyCanonicalized:
    'Правила были нормализованы, отсортированы и очищены от дубликатов. В редакторе показана сохранённая версия.',
  policyBroadWarning:
    'Правило {{index}} может охватить большую часть вашей почты, так как совпадает с вашим адресом или доменом.',
  policyInactiveWarning:
    'У правила {{index}} сейчас нет активных целей. Сохранённое правило сохраняется.',
  policyConflictTitle: 'Настройки доступа изменились после открытия',
  policyConflictDescription:
    'Ваши правки сохранены. Просмотрите текущие правила, прежде чем сохранять снова.',
  policyInspect: 'Посмотреть текущие правила',
  policyReviewTitle: 'Текущие правила доступа',
  policyReviewDescription:
    'Сравните текущие правила с вашим черновиком. Просмотр ничего не сохраняет и не открывает доступ.',
  policyUseReviewed: 'Правила проверены — вернуться к черновику',
  policyDraft: 'Ваш черновик',
  policyGateOff:
    'Редактирование правил и предпросмотр количества сейчас недоступны. Вы по-прежнему можете просматривать правила и историю или остановить доступ.',
  policyPreviewTitle: 'Предпросмотр доступа',
  policyPreviewDescription:
    'Подсчёт только по вашему основному ящику. Содержимое писем не отображается.',
  policyPreviewReady: 'Готово к предпросмотру',
  policyPreviewComplete: 'Предпросмотр завершён',
  policyPreviewPartial: 'Частичный предпросмотр',
  policyPreviewRunning: 'Идёт предпросмотр',
  policyPreviewCancelled: 'Предпросмотр отменён',
  policyPreviewStale: 'Предпросмотр устарел',
  policyPreviewStaleDescription:
    'Ваш черновик, настройки доступа или актуальные записи изменились, либо этот предпросмотр относится к предыдущему решению. Запустите предпросмотр для этого черновика, чтобы увидеть актуальные цифры.',
  policyPreviewLowerBounds:
    'Эти значения — нижние оценки, а не итоговые суммы.',
  policyPreviewScanned: {
    one: 'Проверена {{count}} цепочка',
    few: 'Проверены {{count}} цепочки',
    many: 'Проверено {{count}} цепочек',
    other: 'Проверено {{count}} цепочки',
  },
  policyPreviewSnapshot: 'По состоянию на {{time}}',
  policyPreviewLive:
    'Динамические правила для людей и компаний могут измениться после этого снимка. Участник команды всё ещё может делиться собственной копией.',
  policyPreviewRun: 'Запустить предпросмотр',
  policyPreviewAgain: 'Запустить предпросмотр снова',
  policyPreviewReplace: 'Заменить текущий предпросмотр',
  policyPreviewCancel: 'Отменить предпросмотр',
  policyPreviewRefresh: 'Обновить подсчёт',
  policyAtLeast: {
    one: 'Не менее {{count}}',
    few: 'Не менее {{count}}',
    many: 'Не менее {{count}}',
    other: 'Не менее {{count}}',
  },
  policyCountCurrent: 'Доступно сейчас',
  policyCountProposed: 'Будет доступно',
  policyCountAdded: 'Добавится',
  policyCountRemoved: 'Будет скрыто',
  policyCountRetained: 'Останется доступным',
  policyCountDenied: 'Скрыто исключениями',
  policyHistoryTitle: 'История доступа',
  policyHistoryDescription:
    'Изменения, внесённые вами, вашими агентами, при объединении записей и администраторами команды, остановившими ваш доступ.',
  policyHistoryRecent: 'Недавние изменения',
  policyHistoryEmpty: 'Изменений пока нет.',
  policyHistoryOlder: 'Загрузить более ранние изменения',
  policyHistoryReadOnly:
    'Открытие сохранённого описания правил не меняет, чем вы делитесь.',
  policyViewRules: 'Посмотреть правила',
  policyActionRules: 'Правила доступа заменены',
  policyActionAll: 'Открыт доступ ко всей подходящей почте',
  policyActionWithdraw: 'Доступ остановлен',
  policyActionRevoke: 'Доступ к почтовому ящику отозван',
  policyActionTargets: 'Изменились цели динамических правил',
  policyActionMerged: 'Компании объединены',
  policyActionPeopleMerged: 'Люди объединены',
  policyActionStoppedByAdmin: 'Остановлено администратором команды',
  emailSharingChangedBody:
    'Компании, указанные в ваших правилах доступа, были объединены, поэтому ваши правила обновились.',
  emailSharingChangedPeopleBody:
    'Люди, указанные в ваших правилах доступа, были объединены, поэтому ваши правила обновились.',
  emailSharingStoppedByAdminBody:
    'Администратор команды остановил отправку вашей почты в CRM. Вы можете включить её снова в настройках CRM.',
  emailSharingStoppedByAdminTrashedBody:
    'Администратор команды остановил отправку вашей почты в CRM и переместил записи, добавленные только вашим ящиком ({{records}}), в корзину, где администраторы могут их восстановить. Вы можете включить отправку снова в настройках CRM.',
  policyActionUnknown: 'Настройки доступа изменены',
  policyActorMember: 'Вы',
  policyActorAgent: 'Ваш агент',
  policyActorApi: 'Ваша авторизованная сессия API',
  policyActorSystem: 'Система',
  policyActorUnknown: 'Автор неизвестен',
  policyAttribution: '{{actor}} · {{time}}',
  policyUpdated: 'Обновлено: {{actor}} · {{time}}',
  policyRevisionTitle: 'Сохранённые правила доступа',
  policyRevisionUnavailable: 'Это сохранённое описание недоступно.',
  policyRevisionDescription:
    'Это сохранённое описание. Цели для людей и компаний вычисляются динамически — это не исторический список включённых писем.',
  policyFormatTitle: 'Пять типов селекторов',
  policyFormatDescription:
    'Используйте schema_version: 1 и массив include. Пустой массив ничего не выбирает. Правила работают по принципу «хотя бы одно совпадение»; исключения всегда имеют приоритет.',
  policyModeTitle: 'Изменить доступ к почте',
  policyModeDescription: 'Выберите, чем делится ваш основной почтовый ящик.',
  policyModeCurrent: 'Текущий режим',
  policyModeSelected: 'По правилам',
  policyModeAll: 'Вся подходящая почта',
  policyModeAllDescription:
    'Открыть доступ ко всем прошлым и будущим письмам с учётом ваших исключений.',
  policyReviewAll: 'Открыть доступ ко всей подходящей почте',
  policyReviewAllDescription:
    'Все подходящие прошлые и будущие письма из {{mailbox}} станут доступны вашей команде. Заблокированные домены, настройки личной почты и исключённые цепочки продолжат действовать.',
  policySharingOptions: 'Параметры доступа',
  policyStoppedTitle: 'Доступ к почте остановлен',
  policyStoppedDescription:
    'Ваш почтовый ящик больше не отправляет письма в эту команду.',
  policyInboxConnected:
    'Почтовый ящик остаётся подключённым. Вы сможете снова открыть доступ позже.',
  policyBack: 'Назад в CRM',
  policySettingsDescription:
    'Управляйте доступом к почте и настраивайте воронку сделок команды.',
  privacyExcludeThread: 'Исключить цепочку из CRM',
  privacyThreadExcluded:
    'Ваша цепочка исключена из CRM. Её можно настроить в параметрах почты; копия участника команды всё ещё может быть доступна.',
  privacyThreadsTitle: 'Исключённые цепочки',
  privacyThreadsDescription:
    'Скрывается только ваша копия. Чтобы добавить цепочку, выберите «Исключить цепочку из CRM» в её меню.',
  privacyNoThreads: 'Исключённых цепочек нет.',
  privacyThreadNoSubject: '(Без темы)',
  privacyRestoreThread: 'Убрать',
  privacyRestoreThreadLabel: 'Убрать «{{subject}}» из исключённых цепочек',
  privacyIncludeThread: 'Убрать из исключённых цепочек',
  privacyThreadNotOwned: 'Эта цепочка находится не в вашем почтовом ящике.',
  privacyThreadNotShared: 'Ваша почта не передаётся в CRM.',
  privacyThreadOtherMailbox: 'Этот почтовый ящик не передаётся в CRM.',
  privacyThreadNoTeam: 'Присоединитесь к команде, чтобы делиться почтой с CRM.',
  privacyThreadLoading: 'Проверка доступа почты к CRM…',
  privacyThreadLoadFailed:
    'Не удалось проверить доступ почты к CRM. Попробуйте снова.',
  privacyThreadSaving: 'Сохранение настроек доступа почты к CRM…',
  privacyThreadsFirst: 'На первую страницу',
  privacyThreadsNext: 'Следующая страница',

  email: 'Email',
  addEmail: 'Добавить email',
  manageContactEmail: 'Параметры email: {{email}}',
  contactEmailLabel: 'Email: {{email}}',
  contactEmailSummary: {
    one: 'Email: {{email}} и ещё {{count}}',
    few: 'Email: {{email}} и ещё {{count}}',
    many: 'Email: {{email}} и ещё {{count}}',
    other: 'Email: {{email}} и ещё {{count}}',
  },
  makePrimaryContactEmail: 'Сделать основным',
  makeContactEmailPrimaryNamed: 'Сделать {{email}} основным',
  removeContactEmail: 'Удалить',
  removeContactEmailNamed: 'Удалить {{email}}',
  addEmailPlaceholder: 'Добавить адрес email',
  savingContact: 'Сохранение…',
  cancel: 'Отмена',
  company: 'Компания',
  loadingCompanies: 'Загрузка компаний',
  retryContact: 'Повторить',
  addCompany: 'Добавить компанию',
  editContactCompany: 'Изменить компанию контакта',
  noCompany: 'Без компании',
  removeCompany: 'Убрать компанию',
  removeCompanyTitle: 'Отвязать компанию от этого контакта?',
  removeCompanyBody:
    'Контакт, его история переписки и обсуждения сохранятся. Он просто перестанет отображаться в этой компании.',
  contactCompanyLinkedByEmail:
    'Связано по адресу email на домене этой компании.',
  searchCompanies: 'Поиск компаний…',
  contactEditFailed: 'Не удалось сохранить изменение. Попробуйте снова.',
  contactEmailConflict:
    'Этот email уже связан с другим контактом в этой команде.',
  contactEditConflict:
    'Это изменение конфликтует с существующей записью или архивной компанией.',
  contactEditUnavailable:
    'Этот контакт или компания больше недоступны для редактирования.',
  contactEditInvalid:
    'Это изменение недоступно. Проверьте значение и попробуйте снова.',
  phone: 'Телефон',
  addPhone: 'Добавить телефон',
  editPhone: 'Изменить телефон',
  removePhone: 'Удалить телефон',
  savePhone: 'Сохранить',
  callPhone: 'Позвонить на {{number}}',
  phonePlaceholder: 'Номер телефона',
  phoneInvalid: 'Введите корректный номер телефона.',
  phoneChanged: 'Этот номер изменился. Закройте редактор и попробуйте снова.',
  phoneCountry: 'Код страны',
  phoneCountryValue: 'Код страны: {{country}} ({{code}})',
  searchCountries: 'Поиск стран или кодов',
  noMatchingCountries: 'Нет стран по запросу «{{query}}»',
  linkedin: 'LinkedIn',
  addLinkedin: 'Добавить LinkedIn',
  editLinkedin: 'Изменить LinkedIn',
  removeLinkedin: 'Удалить LinkedIn',
  openLinkedin: 'Открыть LinkedIn',
  saveLinkedin: 'Сохранить',
  linkedinPlaceholder: 'linkedin.com/in/name',
  linkedinInvalid:
    'Введите ссылку на профиль LinkedIn, например linkedin.com/in/name.',
  domain: 'Домен',
  domains: 'Домены',
  addDomain: 'Добавить домен',
  manageCompanyDomain: 'Параметры домена: {{domain}}',
  companyDomainLabel: 'Домен: {{domain}}',
  companyDomainSummary: {
    one: 'Домен: {{domain}} и ещё {{count}}',
    few: 'Домен: {{domain}} и ещё {{count}}',
    many: 'Домен: {{domain}} и ещё {{count}}',
    other: 'Домен: {{domain}} и ещё {{count}}',
  },
  removeCompanyDomainNamed: 'Удалить {{domain}}',
  companyDomainPlaceholder: 'example.com',
  companyDomainAddHelp:
    'Письма и новые контакты с этого домена привязываются к этой компании.',
  companyDomainRemoveHelp:
    'Контакты и история переписки сохранятся. Новые письма с этого домена больше не будут привязываться к этой компании.',
  companyDomainTaken:
    'Этот домен уже указан у компании «{{company}}». Сначала удалите его там.',
  companyDomainTakenArchived:
    'Этот домен уже указан у архивной компании. Администратор команды может восстановить её или удалить у неё домен.',
  companyDomainInvalid:
    'Этот домен нельзя добавить. Укажите корпоративный домен, например example.com; личные почтовые сервисы добавить нельзя.',
  companyDomainNamesCompany:
    'Компания названа по этому домену. Сначала переименуйте компанию.',
  companyDomainAdminRequired:
    'Синхронизация почты для этой компании выключена, поэтому удалять её домены может только администратор команды.',
  companyDomainUnavailable:
    'Эта компания больше недоступна для редактирования.',

  navigation: 'Навигация по CRM',
  records: 'Записи',
  recordsNavigation: 'Записи CRM',
  viewsNavigation: 'Представления CRM',
  companies: 'Компании',
  people: 'Люди',
  salesTasks: 'Задачи по продажам',
  salesEmail: 'Почта по продажам',
  salesNotes: 'Заметки по продажам',
  salesCalls: 'Звонки по продажам',
  searchSalesTasks: 'Поиск задач по продажам',
  searchSalesEmail: 'Поиск писем по продажам',
  searchSalesNotes: 'Поиск заметок по продажам',
  searchSalesCalls: 'Поиск звонков по продажам',
  pipelines: 'Воронки',
  pipelineEntryPrivate: 'Личная воронка',
  pipelineEntryOpen: 'Открыть «{{name}}»',
  pipelineEntryShowMore: {
    one: 'Показать ещё {{count}}',
    few: 'Показать ещё {{count}}',
    many: 'Показать ещё {{count}}',
    other: 'Показать ещё {{count}}',
  },
  pipelineEntryShowLess: 'Свернуть',
  pipelineEntryEmptyFields: {
    one: '{{count}} пустое поле',
    few: '{{count}} пустых поля',
    many: '{{count}} пустых полей',
    other: '{{count}} пустого поля',
  },
  pipelineEntryEmptyFieldsLabel: {
    one: '{{count}} пустое поле: {{names}}',
    few: '{{count}} пустых поля: {{names}}',
    many: '{{count}} пустых полей: {{names}}',
    other: '{{count}} пустого поля: {{names}}',
  },
  pipelineEntryEmpty: 'Пусто',
  pipelinesNavigation: 'Воронки CRM',
  newPipeline: 'Новая воронка',
  pipelineTeam: 'Командная',
  pipelinePrivate: 'Личная',
  loadingPipelines: 'Загрузка воронок',
  pipelinesLoadFailed: 'Не удалось загрузить воронки. Повторить',
  addToPipeline: 'Добавить в воронку',
  addToPipelineNoCompanyPipelines: 'Воронок для компаний пока нет',
  addToPipelineNoContactPipelines: 'Воронок для контактов пока нет',
  addToPipelineReadOnly: 'Вы не можете добавлять записи в эту воронку',
  addToPipelineBack: 'Назад к воронкам',
  addToPipelineContactAlreadyIn: 'Этот контакт уже есть в этой воронке',
  addToPipelineInStages: 'На этапах: {{stages}}',
  addToPipelineIn: 'Уже в этой воронке',
  addToPipelineLoadingStages: 'Загрузка этапов',
  addToPipelineStagesFailed: 'Не удалось загрузить этапы',
  addToPipelineFormFailed:
    'Не удалось открыть «{{pipeline}}». Попробуйте снова.',
  addToPipelineNoStages: 'Добавить в «{{pipeline}}»',
  addToPipelineUncertain:
    'Не удалось подтвердить добавление в «{{pipeline}}». Проверьте карточку воронок перед повторной попыткой.',
  addedToPipeline: 'Добавлено в «{{pipeline}}»',
  addedToPipelineStage: 'Добавлено в «{{pipeline}}» (этап: {{stage}})',
  lists: 'Списки',
  listsNavigation: 'Списки компаний',
  newList: 'Новый список',
  toolsNavigation: 'Инструменты CRM',
  import: 'Импорт',
  export: 'Экспорт',
  settings: 'Настройки',
  settingsLabel: 'Настройки CRM',
  pipelineTrack: 'Объект отслеживания',
  pipelineTrackChoice: 'Отслеживать: {{choice}}',
  pipelineTrackCompanies: 'Компании',
  pipelineTrackContacts: 'Контакты',
  pipelineTrackGeneric: 'Произвольные записи',
  pipelineTrackCompaniesDescription:
    'Одна строка на компанию — для сделок, клиентов или партнёров.',
  pipelineTrackContactsDescription:
    'Одна строка на человека — для найма, рассылок или дальнейших контактов.',
  pipelineTrackGenericDescription:
    'Строки с произвольными названиями, не привязанные к компании или контакту.',
  addEntry: 'Добавить запись',
  customerContact: 'Клиент / Контакт',
  searchCustomerContact: 'Поиск клиентов и контактов…',
  noCustomerContactFound: 'Клиенты и контакты не найдены',
  stageRequirements: 'Требования к этапам',
  stageRequirementsDescription:
    'Выберите поля, которые нужно заполнить до перехода сделки на этап.',
  stageField: 'Поле этапа',
  chooseStageField: 'Выберите поле этапа',
  requiredStage: 'Обязательный этап',
  chooseStage: 'Выберите этап',
  stageOptionRequired:
    'Сначала добавьте вариант этапа в поле с одиночным выбором.',
  stageRequirementsLifecycle:
    'При переименовании требования сохраняются. При удалении этапа или поля его требования удаляются. Существующие сделки остаются на своих этапах.',
  stageRequirementsSaveFailed:
    'Не удалось сохранить требования. Ваш выбор сохранён; попробуйте снова.',
  savingRequirements: 'Сохранение…',
  saveRequirements: 'Сохранить требования',
  privacyTeamTitle: 'Заблокированные домены',
  privacyPersonalTitle: 'Мои заблокированные домены',
  privacyTeamDescription:
    'Скрывает все прошлые и будущие цепочки с адресами на этих доменах и их поддоменах из общей почты всех участников. Удалить домен могут только администраторы.',
  privacyPersonalDescription:
    'Работает как командный список заблокированных доменов, но только для вашей почты. Копия участника команды всё ещё может быть доступна.',
  privacyNoDomains: 'Заблокированных доменов нет.',
  privacyRemove: 'Удалить',
  privacyRemoveDomain: 'Удалить {{domain}}',
  privacyArchivedCompanyDomainsNote:
    'Архивные компании — восстановите компанию, чтобы удалить её домен.',
  privacyOpenArchivedCompany: 'Открыть компанию',
  privacyOpenArchivedCompanyLabel: 'Открыть архивную компанию для {{domain}}',
  privacyArchivedCompanyConflict:
    'Компания этого домена в архиве. Сначала восстановите компанию, чтобы удалить этот домен.',
  privacyTeamDomainLabel: 'Домен для блокировки в команде',
  privacyPersonalDomainLabel: 'Домен для блокировки в моей почте',
  privacyDomainPlaceholder: 'example.com',
  privacyCompanyMailboxDomain:
    'Переписка с коллегами на собственном домене компании уже не попадает в CRM. Блокировка этого домена скроет всю почту этого ящика.',
  privacyPersonalMailboxDomain:
    'Блокировка этого домена скроет в CRM всю почту подключённого ящика.',
  privacyAddDomain: 'Добавить домен',
  privacyLoadFailed: 'Не удалось загрузить настройки почты.',
  privacyLoading: 'Загрузка настроек почты…',
  privacyRetry: 'Повторить',
  privacyContributionTitle: 'Ваш вклад почтой',
  privacyConnect: 'Почта не подключена',
  privacyConnectEmail: 'Подключить почту',
  privacyOn: 'Доступ включён',
  privacyOff: 'Доступ отключён',
  privacyConsentDescription:
    'Открывает команде полный доступ к прошлым и будущим письмам этого ящика, кроме заблокированных цепочек. Если позже вы отключите доступ, сможете удалить компании и людей, добавленных только этим ящиком. Сначала проверьте оба списка заблокированных доменов ниже.',
  privacyStopDescription:
    'Остановка уберёт ваши письма из CRM. После этого вы сможете удалить компании и людей, добавленных только вашим ящиком.',
  removalCompanies: {
    one: '{{count}} компания',
    few: '{{count}} компании',
    many: '{{count}} компаний',
    other: '{{count}} компании',
  },
  removalPeople: {
    one: '{{count}} человек',
    few: '{{count}} человека',
    many: '{{count}} человек',
    other: '{{count}} человека',
  },
  removalCompaniesAndPeople: '{{companies}} и {{people}}',
  removalOwnTitle:
    'Удалить также записи, добавленные только вашим ящиком ({{records}})?',
  removalOwnBody:
    'Они будут храниться в корзине в разделе «Настройки → CRM» 30 дней. Записи, с которыми кто-то работал или которые нашёл другой ящик, останутся в CRM.',
  removalAdminTitle:
    'Удалить записи, добавленные только ящиком {{mailbox}} ({{records}})?',
  removalAdminBody:
    'Они будут храниться в корзине 30 дней. Записи, с которыми кто-то работал или которые нашёл другой ящик, останутся в CRM.',
  removalStopsSharing: 'Это также остановит отправку писем из этого ящика.',
  removalArchivedCompanies: {
    one: 'В том числе {{count}} архивная компания. Письма с её доменов могут снова добавить её.',
    few: 'В том числе {{count}} архивные компании. Письма с их доменов могут снова добавить их.',
    many: 'В том числе {{count}} архивных компаний. Письма с их доменов могут снова добавить их.',
    other:
      'В том числе {{count}} архивной компании. Письма с их доменов могут снова добавить их.',
  },
  removalChanged:
    'Список записей, добавленных этим ящиком, изменился с момента запроса. Вот обновлённые данные.',
  removalUnconfirmed:
    'Не удалось подтвердить удаление. Запустите удаление снова, чтобы завершить его; повторно ничего не удалится.',
  removalRemove: 'Удалить',
  removalKeep: 'Оставить',
  removalDone: 'Перемещено в корзину: {{records}}.',
  removalNothing:
    'Записей, добавленных только этим ящиком, для удаления не осталось.',
  removalFailed: 'Не удалось удалить эти записи. Попробуйте снова.',
  removalCheckFailed:
    'Не удалось проверить, что добавил этот ящик. Попробуйте снова.',
  removalChecking: 'Проверяем, что добавил только ваш ящик…',
  removalUnavailable: 'Записи этого ящика больше нельзя удалить.',
  sharedMailboxesTitle: 'Общие почтовые ящики',
  sharedMailboxSharing: 'Передаёт письма в CRM',
  sharedMailboxStopped: 'Передача остановлена',
  sharedMailboxOptions: 'Параметры для {{name}}',
  sharedMailboxRemove: 'Удалить добавленное этим ящиком…',
  sharedMailboxesLoadFailed: 'Не удалось загрузить общие почтовые ящики.',
  trashTitle: 'Корзина',
  trashFrom: 'Из {{mailbox}}',
  trashSummary:
    '{{records}} · Удалено {{removed}} ({{name}}) · Окончательное удаление: {{purge}}',
  trashView: 'Открыть',
  trashViewLabel:
    'Просмотреть удалённое из {{mailbox}} {{removed}}: {{records}}',
  trashRestoreAll: 'Восстановить всё',
  trashRestoreAllLabel:
    'Восстановить всё ({{records}}), удалённое из {{mailbox}} {{removed}}',
  trashRestore: 'Восстановить',
  trashRestoreLabel: 'Восстановить «{{name}}»',
  trashLoadFailed: 'Не удалось загрузить корзину.',
  trashDetailDescription: '{{records}} · Окончательное удаление: {{purge}}.',
  trashCompanies: 'Компании',
  trashPeople: 'Люди',
  trashArchived: 'В архиве',
  trashUnlisted: {
    one: 'Ещё {{count}} запись не показана в списке. «Восстановить всё» восстановит и её.',
    few: 'Ещё {{count}} записи не показаны в списке. «Восстановить всё» восстановит и их.',
    many: 'Ещё {{count}} записей не показаны в списке. «Восстановить всё» восстановит и их.',
    other:
      'Ещё {{count}} записи не показаны в списке. «Восстановить всё» восстановит и их.',
  },
  trashGone: 'Это удаление больше не находится в корзине.',
  trashRestored: 'Восстановлено: {{records}}.',
  trashRestoredUncounted: 'Восстановлено.',
  trashSkipped:
    'Не восстановлено: {{records}} — их домен или адрес уже снова есть в CRM.',
  trashRestoreFailed: 'Не удалось восстановить. Попробуйте снова.',
  privacyReviewBlacklists:
    'Проверьте оба списка заблокированных доменов ниже перед включением доступа.',
  privacyStop: 'Остановить отправку моих писем',
  privacyShare: 'Делиться моими письмами с CRM',
  privacyBanner: 'Ваши письма не передаются в CRM.',
  privacyReview: 'Проверить и включить',
  privacyDialogTitle: 'Передача ваших писем в CRM',
  privacyClose: 'Закрыть',
  privacyCompanySettings: 'Настройки передачи почты',
  privacyCompanyDescription:
    'Управляйте передачей писем из вашего ящика и исключёнными доменами. Исключения почты сохраняют записи компаний и контактов.',
  privacyUpdateFailed: 'Не удалось обновить настройки почты CRM',
  privacyRefreshFailed:
    'Настройки почты сохранены, но часть представлений не удалось обновить. Перезагрузите страницу, чтобы увидеть актуальное состояние.',
  mergeWith: 'Объединить с…',
  mergeCompanies: 'Объединить компании',
  mergeButton: 'Объединить',
  mergePickTitle: 'Объединить с другой компанией',
  mergePickDescription: 'Выберите компании, которые совпадают с «{{name}}».',
  mergeSearchLabel: 'Поиск компаний',
  mergeSearchPlaceholder: 'Поиск по названию или домену',
  mergeNoMatches: 'Других подходящих компаний нет.',
  mergeSearchFailed: 'Не удалось выполнить поиск компаний.',
  mergeTooMany: {
    one: 'За один раз можно объединить не более {{count}} компании.',
    few: 'За один раз можно объединить не более {{count}} компаний.',
    many: 'За один раз можно объединить не более {{count}} компаний.',
    other: 'За один раз можно объединить не более {{count}} компаний.',
  },
  mergeKeepTitle: 'Объединить компании',
  mergeKeepDescription:
    'Выберите компанию, которую нужно оставить. Она сохранит своё название, основной домен и значения. Всё остальное перенесётся в неё.',
  mergeKeepLabel: 'Компания, которую оставить',
  mergeContinue: 'Продолжить',
  mergeReviewAction: 'Проверить объединение',
  mergeReviewTitle: 'Объединить в «{{name}}»',
  mergeReviewDescription: {
    one: 'Запись {{names}} будет удалена. Ссылки на неё будут открывать «{{name}}».',
    few: 'Записи {{names}} будут удалены. Ссылки на них будут открывать «{{name}}».',
    many: 'Записи {{names}} будут удалены. Ссылки на них будут открывать «{{name}}».',
    other:
      'Записи {{names}} будут удалены. Ссылки на них будут открывать «{{name}}».',
  },
  mergeDomains: 'Домены',
  mergePrimary: 'Основной',
  mergeMovesTo: 'Переносится в «{{name}}»',
  mergeMovesNothing: 'Больше ничего не привязано.',
  mergeMovePeople: {
    one: '{{count}} человек',
    few: '{{count}} человека',
    many: '{{count}} человек',
    other: '{{count}} человека',
  },
  mergeMoveEntries: {
    one: '{{count}} запись воронки',
    few: '{{count}} записи воронки',
    many: '{{count}} записей воронки',
    other: '{{count}} записи воронки',
  },
  mergeMoveLinks: {
    one: '{{count}} связанный элемент',
    few: '{{count}} связанных элемента',
    many: '{{count}} связанных элементов',
    other: '{{count}} связанного элемента',
  },
  mergeMoveMessages: {
    one: '{{count}} сообщение в обсуждении',
    few: '{{count}} сообщения в обсуждении',
    many: '{{count}} сообщений в обсуждении',
    other: '{{count}} сообщения в обсуждении',
  },
  mergePipelines: 'Воронки',
  mergeSharedPipeline: {
    one: '{{pipeline}}: {{count}} запись после объединения',
    few: '{{pipeline}}: {{count}} отдельные записи после объединения',
    many: '{{pipeline}}: {{count}} отдельных записей после объединения',
    other: '{{pipeline}}: {{count}} отдельной записи после объединения',
  },
  mergeConflicts: 'Разные значения',
  mergeConflictKept: 'Сохранено',
  mergeConflictDropped: 'Отброшено',
  mergeConflictValue: 'Значение',
  mergeEmailSync: 'Синхронизация почты',
  mergeSyncOn: 'Остаётся включённой для «{{name}}»',
  mergeSyncOff: 'Остаётся выключенной для «{{name}}»',
  mergeSyncKeptOut: 'Письма с доменов {{domains}} по-прежнему исключены',
  mergeSharing: 'Передача почты участниками команды',
  mergeSharingDescription: {
    one: '{{count}} участник команды делится почтой от объединяемой компании.',
    few: '{{count}} участника команды делятся почтой от объединяемой компании.',
    many: '{{count}} участников команды делятся почтой от объединяемой компании.',
    other:
      '{{count}} участника команды делятся почтой от объединяемой компании.',
  },
  mergeSharingLabel: 'Их настройки доступа',
  mergeSharingKeep: 'Продолжить делиться теми же письмами',
  mergeSharingStop: 'Остановить передачу',
  mergeSharingTooLarge:
    'Для сохранения доступа потребуется больше правил, чем поддерживается в их настройках.',
  mergeUndoWarning: 'Это действие нельзя отменить.',
  mergeConfirm: {
    one: 'Объединить {{count}} компанию',
    few: 'Объединить {{count}} компании',
    many: 'Объединить {{count}} компаний',
    other: 'Объединить {{count}} компании',
  },
  mergeMerging: 'Объединение…',
  mergeSameAddressTitle: 'У двух людей здесь одинаковый адрес email',
  mergeSameAddressBody:
    'В одной компании адрес может быть указан только один раз, а объединение компаний не объединяет людей. Отвяжите одного из них от компании, затем повторите объединение.',
  mergeSameAddressPerson: '{{name}} ({{address}}) — {{company}}',
  mergeSameAddressPeopleBlocked:
    'При объединении этих компаний объединяются и люди с общим адресом, но часть из них пока нельзя объединить.',
  mergePeopleGroupArchived:
    'Восстановите записи ({{names}}), чтобы объединить их вместе с этими компаниями.',
  mergeRestorePeople: 'Восстановить',
  mergeRestorePeopleLabel: 'Восстановить: {{names}}',
  mergeRestoreFailed: 'Не удалось восстановить: {{names}}. Попробуйте снова.',
  mergePeopleGroupTooMany: {
    one: 'Адрес {{address}} указан у {{count}} человека — больше максимума для одного объединения ({{max}}).',
    few: 'Адрес {{address}} указан у {{count}} человек — больше максимума для одного объединения ({{max}}).',
    many: 'Адрес {{address}} указан у {{count}} человек — больше максимума для одного объединения ({{max}}).',
    other:
      'Адрес {{address}} указан у {{count}} человек — больше максимума для одного объединения ({{max}}).',
  },
  mergePeopleTooManyGroups: {
    one: 'В этих компаниях {{count}} группа людей с общими адресами — больше максимума для одного объединения ({{max}}). Объедините меньше компаний за раз.',
    few: 'В этих компаниях {{count}} группы людей с общими адресами — больше максимума для одного объединения ({{max}}). Объедините меньше компаний за раз.',
    many: 'В этих компаниях {{count}} групп людей с общими адресами — больше максимума для одного объединения ({{max}}). Объедините меньше компаний за раз.',
    other:
      'В этих компаниях {{count}} группы людей с общими адресами — больше максимума для одного объединения ({{max}}). Объедините меньше компаний за раз.',
  },
  mergePeopleGroupsTitle: 'Люди в нескольких из этих компаний',
  mergePeopleGroupsBody:
    'У каждой группы общий адрес email, поэтому при объединении они станут одним человеком. Выберите, кого оставить.',
  mergePeopleGroupKeepLabel: 'Кого оставить для {{address}}',
  mergePeopleGroupPerson: '{{name}} — {{company}}',
  mergeArchived: 'В архиве',
  mergeBlockedTitle: 'Эти компании пока нельзя объединить',
  mergeNothingChanged: 'Ничего не изменилось.',
  mergeStale: 'После проверки данные изменились. Проверьте ещё раз.',
  mergeUnconfirmed:
    'Не удалось подтвердить объединение. Запустите его снова, чтобы завершить; дважды оно не выполнится.',
  mergeAvailabilityUnknown:
    'Не удалось проверить, включено ли объединение для вашей команды. Попробуйте снова.',
  mergeReviewUnanswered:
    'Не удалось загрузить проверку объединения. Попробуйте снова.',
  mergeWaitingForConnection:
    'Нет подключения к сети. Объединение завершится, когда вы снова будете онлайн — это окно можно закрыть.',
  mergeHeld:
    'Отправка объединения занимает больше времени, чем обычно. Оно завершится само — это окно можно закрыть.',
  mergeNotFinished: 'Объединение с «{{name}}» не завершилось. {{reason}}',
  mergeUnconfirmedClosed:
    'Не удалось подтвердить объединение с «{{name}}». Если записи всё ещё отображаются отдельно, объедините их снова.',
  mergeStaleClosed:
    'После проверки данные изменились. Начните объединение заново.',
  mergeRefusePermission:
    'Объединять компании могут только администраторы и владельцы команды.',
  mergeRefuseUnavailable:
    'Объединение компаний пока недоступно для вашей команды.',
  mergeRefuseMissing: 'Одна из этих компаний больше не существует.',
  mergeRefuseArchived:
    'Одна из этих компаний в архиве. Сначала восстановите её.',
  mergeRefuseMerged: 'Одна из этих компаний уже была объединена с другой.',
  mergeRefuseTooLarge:
    'Для сохранения доступа участников команды потребуется больше правил, чем поддерживается. Выберите остановку передачи.',
  mergeRefuseGeneric: 'Не удалось объединить эти компании.',
  mergeDone: 'Компании объединены',
  mergeDoneDetail: {
    one: 'Запись {{names}} теперь объединена с «{{name}}».',
    few: 'Записи {{names}} теперь объединены с «{{name}}».',
    many: 'Записи {{names}} теперь объединены с «{{name}}».',
    other: 'Записи {{names}} теперь объединены с «{{name}}».',
  },
  mergeOpen: 'Открыть',
  mergePeople: 'Объединить людей',
  mergePeoplePickTitle: 'Объединить с другим человеком',
  mergePeoplePickDescription: 'Выберите людей, которые совпадают с «{{name}}».',
  mergePeopleSearchLabel: 'Поиск людей',
  mergePeopleSearchPlaceholder: 'Поиск по имени или email',
  mergePeopleNoMatches: 'Других подходящих людей нет.',
  mergePeopleSearchFailed: 'Не удалось выполнить поиск людей.',
  mergePeopleTooMany: {
    one: 'За один раз можно объединить не более {{count}} человека.',
    few: 'За один раз можно объединить не более {{count}} человек.',
    many: 'За один раз можно объединить не более {{count}} человек.',
    other: 'За один раз можно объединить не более {{count}} человек.',
  },
  mergePeopleKeepTitle: 'Объединить людей',
  mergePeopleKeepDescription:
    'Выберите человека, запись которого нужно оставить. Сохранятся имя, компания, основной адрес и значения. Всё остальное перенесётся в эту запись.',
  mergePeopleKeepLabel: 'Кого оставить',
  mergePeopleReviewDescription: {
    one: 'Запись {{names}} будет удалена. Ссылки на неё будут открывать «{{name}}».',
    few: 'Записи {{names}} будут удалены. Ссылки на них будут открывать «{{name}}».',
    many: 'Записи {{names}} будут удалены. Ссылки на них будут открывать «{{name}}».',
    other:
      'Записи {{names}} будут удалены. Ссылки на них будут открывать «{{name}}».',
  },
  mergeAddresses: 'Адреса',
  mergePeopleMovesNothing: 'Больше ничего не привязано.',
  mergePeopleSharingDescription: {
    one: '{{count}} участник команды делится почтой от объединяемого контакта.',
    few: '{{count}} участника команды делятся почтой от объединяемого контакта.',
    many: '{{count}} участников команды делятся почтой от объединяемого контакта.',
    other:
      '{{count}} участника команды делятся почтой от объединяемого контакта.',
  },
  mergePeopleConfirm: {
    one: 'Объединить {{count}} человека',
    few: 'Объединить {{count}} человек',
    many: 'Объединить {{count}} человек',
    other: 'Объединить {{count}} человек',
  },
  mergeDifferentCompaniesTitle:
    'Некоторые из этих людей относятся к другим компаниям',
  mergeDifferentCompaniesBody:
    'Человек в другой компании с рабочим адресом или без адреса не может сменить компанию при объединении. Сначала объедините их компании или оставьте запись, привязанную к нужной компании.',
  mergeDifferentCompaniesPerson: '{{name}} — {{company}}',
  mergePeopleBlockedTitle: 'Этих людей пока нельзя объединить',
  mergePeopleRefusePermission:
    'Объединять людей могут только администраторы и владельцы команды.',
  mergePeopleRefuseUnavailable:
    'Объединение людей пока недоступно для вашей команды.',
  mergePeopleRefuseMissing: 'Один из этих людей больше не существует.',
  mergePeopleRefuseArchived:
    'Один из этих людей в архиве. Сначала восстановите запись.',
  mergePeopleRefuseMerged:
    'Один из этих людей уже был объединён с другой записью.',
  mergePeopleRefuseGeneric: 'Не удалось объединить этих людей.',
  mergePeopleDone: 'Люди объединены',
  mergePeopleDoneDetail: {
    one: 'Запись {{names}} объединена с «{{name}}».',
    few: 'Записи {{names}} объединены с «{{name}}».',
    many: 'Записи {{names}} объединены с «{{name}}».',
    other: 'Записи {{names}} объединены с «{{name}}».',
  },
  // A contact chip whose address matches no one in the team's CRM.
  mentionContactNotFound: 'Этого человека нет в вашей CRM.',
  mentionCompanyNotFound: 'Этой компании нет в вашей CRM.',
  // A contact chip whose CRM lookup failed (offline, or the server refused).
  mentionContactLookupFailed: 'Не удалось открыть этого человека.',
  mentionCompanyLookupFailed: 'Не удалось открыть эту компанию.',
  // The foot of a contact chip's hover card, which only a pointer opens.
  mentionContactCardHint: 'Нажмите, чтобы открыть карточку контакта',
  mentionCompanyCardHint: 'Нажмите, чтобы открыть карточку компании',
  // Uncopied legacy Stage, Owner, or Revenue rows still shown on a company.
  legacyCompanyDealFieldsNote: {
    one: 'Сделки теперь хранятся в записях воронок. Это значение доступно только для чтения.',
    few: 'Сделки теперь хранятся в записях воронок. Эти значения доступны только для чтения.',
    many: 'Сделки теперь хранятся в записях воронок. Эти значения доступны только для чтения.',
    other:
      'Сделки теперь хранятся в записях воронок. Эти значения доступны только для чтения.',
  },
};
