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
    'Используйте правила типов thread, address, contact, domain и company с полем kind. Для людей, компаний и цепочек указывайте ID их записей.',
  policyJsonLabel: 'JSON правил доступа',
  policyFormat: 'Формат правил',
  policyWhenSaved: 'При сохранении',
  policySaveEffect:
    'Сохранение проверяет и заменяет активные правила и запускает отправку подходящих писем. Предпросмотр необязателен.',
  policySave: 'Сохранить и открыть доступ',
  policySaving: 'Проверка и сохранение…',
  policySaved: 'Правила сохранены. Подходящие письма теперь доступны команде.',
  policyInvalidJson:
    'Проверьте JSON. Укажите schema_version: 1 и список include с правилами, у которых есть поле kind.',
  policyCanonicalized:
    'Правила были нормализованы, отсортированы и очищены от дубликатов. В редакторе показана сохранённая версия.',
  policyBroadWarning:
    'Правило {{index}} может охватить большую часть вашей почты, так как совпадает с вашим собственным адресом.',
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
  companyDomainTaken: 'Этот домен уже указан у компании «{{company}}».',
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
  sharedMailboxRemove: 'Удалить',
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
  mergeDifferentCompaniesTitle: 'Оставьте другую запись',
  mergeDifferentCompaniesBody:
    'Синхронизация почты вернёт этих людей в их компании. Оставьте вместо этого запись одного из них.',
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
  policySelectedMailbox: 'По правилам',
  policyAllMailbox: 'Вся подходящая почта',
  policyOffMailbox: 'Доступ отключён',
  policyOffRulesKept:
    'Доступ остаётся отключённым из-за сохранённых правил, пока не появится их редактирование',
  policyStopping: 'Основной ящик · Отключаем доступ…',
  policyThreadMailboxDescription: 'Эта цепочка в ящике {{mailbox}}',
  policyRecordsRemainShared:
    'При отключении копии писем из этого ящика скрываются. Вы можете удалить компании и людей, добавленных только этим ящиком; всё остальное остаётся. Подходящая копия участника команды всё ещё может быть видна.',
  policyEditorMailboxDescription:
    'Замените правила доступа для {{mailbox}} на JSON. Ваш агент тоже может ими управлять.',
  policyRewrite: 'Переписать',
  policyRewriteHint: 'Попросить Rox переписать эти правила',
  policyRewriteInstruction: 'Как Rox должен изменить правила?',
  policyRewriting: 'Переписываем правила…',
  policyRewriteFailed: 'Не удалось переписать правила',
  policyRewriteNoPerson: 'В CRM нет человека по запросу «{{value}}».',
  policyRewriteNoCompany: 'В CRM нет компании по запросу «{{value}}».',
  policyRewriteNoThread: 'В этом ящике нет цепочки по запросу «{{value}}».',
  policyRewriteManyPeople:
    'По запросу «{{value}}» нашлось несколько человек. Укажите адрес почты.',
  policyRewriteManyCompanies:
    'По запросу «{{value}}» нашлось несколько компаний. Укажите домен.',
  policyRewriteManyThreads:
    'По запросу «{{value}}» нашлось несколько цепочек. Добавьте слова из темы.',
  policyRewriteTooMany: {
    one: 'Укажите за один раз не больше {{count}} человека, компании или цепочки.',
    few: 'Укажите за один раз не больше {{count}} людей, компаний или цепочек.',
    many: 'Укажите за один раз не больше {{count}} людей, компаний или цепочек.',
    other:
      'Укажите за один раз не больше {{count}} людей, компаний или цепочек.',
  },
  policyRewriteTooManyPeople: {
    one: 'Укажите за один раз не больше {{count}} человека или используйте адреса почты.',
    few: 'Укажите за один раз не больше {{count}} человек или используйте адреса почты.',
    many: 'Укажите за один раз не больше {{count}} человек или используйте адреса почты.',
    other:
      'Укажите за один раз не больше {{count}} человек или используйте адреса почты.',
  },
  policyRewriteUnchanged: 'Правила уже так работают.',
  policyRuleNeedsKind: 'В правиле {{index}} нужно поле kind.',
  shareRulesKept:
    'Доступ остаётся отключённым из-за сохранённых правил, пока не появится их редактирование.',
  policyPreviewMailboxDescription:
    'Числа только для {{mailbox}}. Содержимое писем не показывается.',
  policyHistoryMailboxDescription:
    'Изменения для {{mailbox}}, внесённые вами, агентами, объединениями и администраторами команды.',
  policyModeMailboxDescription: 'Выберите, что {{mailbox}} передаёт в CRM.',
  policyStoppedMailboxDescription:
    '{{mailbox}} больше не передаёт письма этой команде.',
  policySharedInboxConnected:
    'Ящик остаётся подключённым. Доступ можно снова открыть позже.',
  companySearchFailed: 'Не удалось выполнить поиск по всем компаниям.',
  phoneTooShort: 'Номер слишком короткий.',
  phonesUnavailable:
    'Номера телефонов пока нельзя добавлять. Удалите номер и попробуйте ещё раз.',
  phonesUnchecked:
    'Не удалось проверить, можно ли добавлять номера телефонов. Попробуйте ещё раз.',
  role: 'Роль',
  addRole: 'Добавить роль',
  editRole: 'Изменить роль',
  removeRole: 'Удалить роль',
  saveRole: 'Сохранить',
  rolePlaceholder: 'Владелец',
  roleRequired: 'Введите роль.',
  roleAtLimit: {
    one: 'Не больше {{count}} символа.',
    few: 'Не больше {{count}} символов.',
    many: 'Не больше {{count}} символов.',
    other: 'Не больше {{count}} символов.',
  },
  roleCut: {
    one: 'Вставленный текст сокращён до {{count}} символа.',
    few: 'Вставленный текст сокращён до {{count}} символов.',
    many: 'Вставленный текст сокращён до {{count}} символов.',
    other: 'Вставленный текст сокращён до {{count}} символов.',
  },
  roleInvalid: {
    one: 'Введите роль длиной не больше {{count}} символа.',
    few: 'Введите роль длиной не больше {{count}} символов.',
    many: 'Введите роль длиной не больше {{count}} символов.',
    other: 'Введите роль длиной не больше {{count}} символов.',
  },
  openCompanyWebsite: 'Открыть {{domain}}',
  openWebsite: 'Открыть сайт',
  copyCompanyWebsiteLink: 'Скопировать ссылку на {{domain}}',
  copyLink: 'Скопировать ссылку',
  companyDomainEnter: 'Введите домен, например example.com',
  newContact: 'Новый контакт',
  contactName: 'Имя контакта',
  contactNameRequired: 'Введите имя',
  contactNameTooLong: {
    one: 'Имя должно быть не длиннее {{count}} символа',
    few: 'Имя должно быть не длиннее {{count}} символов',
    many: 'Имя должно быть не длиннее {{count}} символов',
    other: 'Имя должно быть не длиннее {{count}} символов',
  },
  contactEmailInvalid:
    'Введите адрес, например jane@example.com, или оставьте поле пустым',
  createContact: 'Создать контакт',
  contactQueued: 'Контакт скоро будет создан',
  contactExists: 'Контакт с таким адресом уже есть.',
  contactCompanyArchived: 'Компания этого контакта в архиве.',
  contactCompanyArchivedRestore:
    'Компания этого контакта в архиве. Сначала восстановите её.',
  contactCreateFailed: 'Не удалось создать контакт. Попробуйте ещё раз.',
  newCompany: 'Новая компания',
  companyName: 'Название компании',
  companyNameRequired: 'Введите название компании',
  companyDomainHint: 'Введите домен, например acme.com',
  companyDomainLinksEmail: 'Письма с этого домена привязываются к компании',
  companyAddContactsByEmail: 'Добавьте контакты компании по адресам почты',
  createCompany: 'Создать компанию',
  companyQueued: 'Компания скоро будет создана',
  companyExists: 'Компания с таким доменом уже есть.',
  companyCreateFailed: 'Не удалось создать компанию. Попробуйте ещё раз.',
  creatingRecord: 'Создаём…',
  crmNotEnabled: 'CRM не включена для вашей команды.',
  checkDetails: 'Проверьте данные и попробуйте ещё раз.',
  createJustMeUnsupported:
    'Пока нельзя создать запись с видимостью «Только я». Попробуйте через несколько минут.',
  createDetailsUnsupported:
    'Роль, телефон и LinkedIn пока нельзя добавить здесь. Оставьте их пустыми или попробуйте через несколько минут.',
  createJustMeAndDetailsUnsupported:
    'Видимость «Только я», роль, телефон и LinkedIn здесь пока недоступны. Попробуйте через несколько минут.',
  createBusy: 'Выполняется другое изменение. Попробуйте ещё раз.',
  chooseCompany: 'Выберите компанию',
  companySearchNoMatch: 'Нет компаний по запросу «{{query}}»',
  noCompaniesYet: 'Компаний пока нет',
  companyValue: 'Компания: {{name}}',
  companyDomainTakenHidden:
    'Этот домен уже есть у компании, которая вам не видна.',
  pipelineImportTitle: 'Импорт в «{{pipeline}}»',
  pipelineImportCompaniesDescription:
    'Загрузите CSV со столбцом Domain и, при желании, Company, например выгрузку воронки. Другие столбцы заполнят столбцы воронки с такими же названиями. Недостающие компании добавятся в CRM.',
  pipelineImportContactsDescription:
    'Загрузите CSV со столбцом Email и, при желании, Contact, например выгрузку воронки. Другие столбцы заполнят столбцы воронки с такими же названиями. Недостающие контакты добавятся в CRM.',
  pipelineImportFile: 'CSV воронки',
  pipelineImportReady: {
    one: '{{count}} запись готова к импорту.',
    few: '{{count}} записи готовы к импорту.',
    many: '{{count}} записей готово к импорту.',
    other: '{{count}} записи готово к импорту.',
  },
  pipelineImportFills: 'Заполнит: {{columns}}.',
  pipelineImportIgnored:
    'Пропустит столбцы, которые эта воронка не может заполнить: {{columns}}.',
  pipelineImportNoDomain: {
    one: 'Пропустит {{count}} строку без домена.',
    few: 'Пропустит {{count}} строки без домена.',
    many: 'Пропустит {{count}} строк без домена.',
    other: 'Пропустит {{count}} строки без домена.',
  },
  pipelineImportNoEmail: {
    one: 'Пропустит {{count}} строку без адреса почты.',
    few: 'Пропустит {{count}} строки без адреса почты.',
    many: 'Пропустит {{count}} строк без адреса почты.',
    other: 'Пропустит {{count}} строки без адреса почты.',
  },
  pipelineImportInvalidCells: {
    one: 'Оставит пустым {{count}} значение, которое не подходит столбцу.',
    few: 'Оставит пустыми {{count}} значения, которые не подходят столбцу.',
    many: 'Оставит пустыми {{count}} значений, которые не подходят столбцу.',
    other: 'Оставит пустыми {{count}} значения, которые не подходят столбцу.',
  },
  pipelineImportInvalidPhones: {
    one: 'Пропустит {{count}} неверный номер телефона.',
    few: 'Пропустит {{count}} неверных номера телефона.',
    many: 'Пропустит {{count}} неверных номеров телефона.',
    other: 'Пропустит {{count}} неверных номера телефона.',
  },
  pipelineImportExtraPhones: {
    one: 'Пропустит {{count}} номер телефона сверх 10 на человека.',
    few: 'Пропустит {{count}} номера телефона сверх 10 на человека.',
    many: 'Пропустит {{count}} номеров телефона сверх 10 на человека.',
    other: 'Пропустит {{count}} номера телефона сверх 10 на человека.',
  },
  pipelineImportUnsupportedRows: {
    one: 'Пропустит {{count}} строку с неподдерживаемым значением Outcome или валютой.',
    few: 'Пропустит {{count}} строки с неподдерживаемыми значениями Outcome или валютами.',
    many: 'Пропустит {{count}} строк с неподдерживаемыми значениями Outcome или валютами.',
    other:
      'Пропустит {{count}} строки с неподдерживаемыми значениями Outcome или валютами.',
  },
  pipelineImportAdded: {
    one: 'Добавлена {{count}} запись.',
    few: 'Добавлено {{count}} записи.',
    many: 'Добавлено {{count}} записей.',
    other: 'Добавлено {{count}} записи.',
  },
  pipelineImportPresent: {
    one: '{{count}} уже в этой воронке.',
    few: '{{count}} уже в этой воронке.',
    many: '{{count}} уже в этой воронке.',
    other: '{{count}} уже в этой воронке.',
  },
  pipelineImportUnresolvedCompanies: {
    one: 'Не удалось найти или добавить в CRM {{count}} компанию, например с личным доменом вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
    few: 'Не удалось найти или добавить в CRM {{count}} компании, например с личными доменами вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
    many: 'Не удалось найти или добавить в CRM {{count}} компаний, например с личными доменами вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
    other:
      'Не удалось найти или добавить в CRM {{count}} компании, например с личными доменами вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
  },
  pipelineImportUnresolvedContacts: {
    one: 'Не удалось найти или добавить в CRM {{count}} контакт, например с личным доменом вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
    few: 'Не удалось найти или добавить в CRM {{count}} контакта, например с личными доменами вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
    many: 'Не удалось найти или добавить в CRM {{count}} контактов, например с личными доменами вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
    other:
      'Не удалось найти или добавить в CRM {{count}} контакта, например с личными доменами вроде gmail.com. Повторите импорт, чтобы попробовать снова.',
  },
  pipelineImportRun: 'Импортировать',
  pipelineImportReading: 'Читаем файл…',
  pipelineImportCompaniesMatched: {
    one: 'Импортируем… Найдена {{count}} компания',
    few: 'Импортируем… Найдено {{count}} компании',
    many: 'Импортируем… Найдено {{count}} компаний',
    other: 'Импортируем… Найдено {{count}} компании',
  },
  pipelineImportContactsMatched: {
    one: 'Импортируем… Найден {{count}} контакт',
    few: 'Импортируем… Найдено {{count}} контакта',
    many: 'Импортируем… Найдено {{count}} контактов',
    other: 'Импортируем… Найдено {{count}} контакта',
  },
  pipelineImportNoDomainColumn:
    'Нужен столбец Domain с доменами вроде acme.com.',
  pipelineImportNoEmailColumn:
    'Нужен столбец Email с адресами вроде sam@example.com.',
  pipelineImportNoRows: 'Ни в одной строке нет компании или контакта.',
  pipelineImportUnsupportedValues:
    'В строках есть неподдерживаемые значения Outcome или валюты. Используйте варианты из воронки.',
  pipelineImportReadFailed:
    'Не удалось прочитать эту воронку. Попробуйте ещё раз.',
  pipelineImportChooseAgain: 'Выберите CSV ещё раз.',
  pipelineImportPhonesLoading:
    'Настройки телефонов загружаются. Повторите, когда они будут готовы.',
  pipelineImportFailed:
    'Не удалось завершить импорт. Повторите, чтобы добавить недостающие строки.',
  pipelineTrashTitle: 'Переместить воронку в корзину?',
  pipelineTrashBody: 'Воронка и её записи переместятся в корзину.',
  pipelineTrashBodyTracked:
    'Воронка и её записи переместятся в корзину. Компании и контакты останутся в CRM.',
  pipelineTrashConfirm: 'В корзину',
  pipelineTrashAction: 'Переместить воронку в корзину',
  pipelineTrashFailed:
    'Не удалось переместить воронку в корзину. Попробуйте ещё раз.',
  pipelineRenameTitle: 'Переименовать воронку',
  pipelineRenameName: 'Название',
  pipelineRenamePlaceholder: 'Воронка продаж',
  pipelineRenameFailed: 'Не удалось переименовать воронку. Попробуйте ещё раз.',
  pipelineRenameSave: 'Сохранить название',
  pipelineRenameSaving: 'Сохраняем…',
  dealsSettingsTitle: 'Сделки',
  defaultCurrency: 'Валюта по умолчанию',
  defaultCurrencyDescription: 'Валюта существующих сделок не изменится.',
  defaultCurrencyAdminOnly:
    'Валюта существующих сделок не изменится. Менять её могут только администраторы команды.',
  savingSettings: 'Сохраняем',
  policyStoppedSharedSection: 'Общий ящик',
  privacyStoppingStatus: 'Отключаем доступ…',
  removalCheckingShared: 'Проверяем, что добавил только этот ящик…',
  sharedInboxesTitle: 'Общие ящики',
  sharedInboxSummary: 'Общий ящик · {{status}}',
  deletionTitle: 'Удалить: {{records}}?',
  deletionTitleOne: 'Удалить «{{name}}»?',
  deletionTrash: {
    one: 'Запись пробудет 30 дней в корзине: «Настройки → CRM».',
    few: 'Записи пробудут 30 дней в корзине: «Настройки → CRM».',
    many: 'Записи пробудут 30 дней в корзине: «Настройки → CRM».',
    other: 'Записи пробудут 30 дней в корзине: «Настройки → CRM».',
  },
  deletionCompanyPeople: {
    one: 'Вместе с компанией удалится {{count}} человек.',
    few: 'Вместе с компанией удалятся {{count}} человека.',
    many: 'Вместе с компанией удалятся {{count}} человек.',
    other: 'Вместе с компанией удалятся {{count}} человека.',
  },
  deletionDiscussions: {
    one: 'Удалится и {{count}} обсуждение.',
    few: 'Удалятся и {{count}} обсуждения.',
    many: 'Удалятся и {{count}} обсуждений.',
    other: 'Удалятся и {{count}} обсуждения.',
  },
  deletionPipelines: {
    one: 'Записи в {{count}} воронке удалятся через 30 дней.',
    few: 'Записи в {{count}} воронках удалятся через 30 дней.',
    many: 'Записи в {{count}} воронках удалятся через 30 дней.',
    other: 'Записи в {{count}} воронках удалятся через 30 дней.',
  },
  deletionBlockDomain: 'Блокировать почту с {{domain}}',
  deletionBlockDomains: {
    one: 'Блокировать почту с {{domain}} и ещё {{count}} домена',
    few: 'Блокировать почту с {{domain}} и ещё {{count}} доменов',
    many: 'Блокировать почту с {{domain}} и ещё {{count}} доменов',
    other: 'Блокировать почту с {{domain}} и ещё {{count}} доменов',
  },
  deletionMailReturns: {
    one: 'Новое письмо может снова добавить эту запись.',
    few: 'Новые письма могут снова добавить эти записи.',
    many: 'Новые письма могут снова добавить эти записи.',
    other: 'Новые письма могут снова добавить эти записи.',
  },
  deletionChanged:
    'С момента вопроса изменилось то, что будет удалено. Здесь показаны новые числа.',
  deletionUnconfirmed:
    'Не удалось подтвердить удаление. Нажмите «Удалить» ещё раз, чтобы завершить; ничего не удалится дважды.',
  deletionFailed: 'Не удалось удалить. Попробуйте ещё раз.',
  deletionCheckFailed:
    'Не удалось проверить, что будет удалено. Попробуйте ещё раз.',
  deletionPermission: 'Ваша роль не позволяет удалять компании и людей.',
  deletionTooLarge:
    'Слишком много записей для одного удаления. Выберите меньше.',
  deletionUnavailable: {
    one: 'Запись уже удалена или не видна вам.',
    few: 'Записи уже удалены или не видны вам.',
    many: 'Записи уже удалены или не видны вам.',
    other: 'Записи уже удалены или не видны вам.',
  },
  deletionReviewRecords: 'Компании и люди для удаления',
  deletionReviewMore: {
    one: 'и ещё {{count}}',
    few: 'и ещё {{count}}',
    many: 'и ещё {{count}}',
    other: 'и ещё {{count}}',
  },
  deletionReviewLoadingRecord: 'Загружаем запись',
  sharedMailboxRemoveLabel: 'Удалить всё, что добавил ящик {{mailbox}}',
  trashDeletedBy: 'Кто удалил: {{name}}',
  trashDeletionSummary:
    '{{records}} · {{removed}} · Удалится навсегда {{purge}}',
  trashDeletionViewLabel:
    'Показать удалённое: {{records}}, {{name}}, {{removed}}',
  trashDeletionRestoreAllLabel:
    'Восстановить всё: {{records}}, {{name}}, {{removed}}',
  trashPipelineSummary: 'Воронка · В корзине с {{trashed}}',
  trashPipelineRestored: 'Восстановлено: {{name}}.',
  trashPipelineGone: 'Этой воронки больше нет в корзине.',
  trashRestorePermission:
    'Попросите администратора или владельца команды восстановить удалённые записи.',
  trashRestorePermissionOwner:
    'Попросите владельца команды восстановить удалённые записи.',
  privacyStopping: 'Отключаем…',
  privacyShareMailbox: 'Открыть доступ',
  privacyShareMailboxLabel: 'Открыть CRM доступ к {{mailbox}}',
  privacyStopMailbox: 'Отключить доступ',
  privacyStopMailboxLabel: 'Отключить доступ к {{mailbox}}',
  privacyChangeMailboxLabel: 'Изменить доступ к {{mailbox}}',
  privacyViewRulesMailboxLabel: 'Показать правила для {{mailbox}}',
  shareTitle: 'Откройте CRM доступ к своей почте',
  shareAll: 'Открыть доступ ко всей почте',
  shareAllDescription:
    'Команда увидит ваши прошлые и будущие письма. Все, кому вы пишете, появятся в CRM как компании и люди.',
  shareChoose: 'Выбрать, что открыть',
  shareChooseDescription:
    'Выберите компании и людей из своей почты. Только они появятся в CRM, и доступ откроется только к цепочкам с ними.',
  shareAlwaysOut:
    'Заблокированные домены и исключённые цепочки никогда не попадают в CRM.',
  shareReviewBlocked: 'Проверить',
  shareNext: 'Далее',
  shareEditTitle: 'Изменить, к чему открыт доступ',
  sharePickDescription:
    'В CRM появятся только отмеченные компании и люди. Цепочки с ними видны целиком, вместе с остальными участниками.',
  shareSearchLabel: 'Найти или добавить компанию или человека',
  shareSearchPlaceholder: 'Найти или добавить, например acme.com',
  shareCompanies: {
    one: '{{count}} компания',
    few: '{{count}} компании',
    many: '{{count}} компаний',
    other: '{{count}} компании',
  },
  sharePeople: {
    one: '{{count}} человек',
    few: '{{count}} человека',
    many: '{{count}} человек',
    other: '{{count}} человека',
  },
  shareBoth: '{{companies}} и {{people}}',
  shareSelected: 'Выбрано: {{items}}',
  shareSelectedNone: 'Ничего не выбрано',
  shareSelectAll: 'Выбрать все',
  shareClear: 'Очистить',
  shareGroupAdded: 'Добавленные',
  shareGroupTwoWay: 'Вы переписываетесь',
  shareGroupTheyWrote: 'Писали только вам',
  shareGroupYouWrote: 'Писали только вы',
  shareGroupAutomated: 'Автоматические письма и рассылки',
  shareGroupToggle: 'Показать или скрыть: {{group}}',
  shareGroupCount: '{{group}} · {{count}}',
  shareTwoNames: '{{first}}, {{second}}',
  shareNamesAndMore: '{{names}} и ещё {{count}}',
  shareEveryoneIncluded:
    'Включены все из {{domain}}. Снимите отметку с компании, чтобы выбрать людей.',
  shareIncludedWith: 'Включено вместе с {{domain}}.',
  shareStopsSharing:
    'Доступ к вашим цепочкам с ними закроется. Компания останется в CRM.',
  sharePeopleAt: 'Люди из {{domain}}',
  shareMorePeople: 'Ещё {{count}} не показано',
  shareShowMore: 'Показать ещё {{count}}',
  shareInYourList: 'В вашем списке',
  shareMoreFromMail: 'Ещё из вашей почты',
  shareNoMatches: 'В вашем списке ничего не найдено.',
  shareAdd: 'Добавить {{target}}',
  shareAddNoMail: 'Переписки пока нет. Доступ откроется к будущим цепочкам.',
  shareAddChecking: 'Проверяем…',
  shareCheckFailed: 'Не удалось проверить. Попробуйте ещё раз.',
  shareReload: 'Обновить',
  shareInvalidAddress: 'Введите адрес полностью, например name@example.com',
  shareOwnDomain: '{{domain}} — ваша компания. Коллеги не попадают в CRM.',
  shareOwnAddress: 'Это ваш собственный адрес.',
  shareTeammateDomain:
    '{{domain}} — домен участника команды. Коллеги не попадают в CRM.',
  shareTeamBlocked:
    'Команда блокирует {{domain}}, поэтому доступ к этим цепочкам не открывается.',
  sharePersonalBlocked:
    'Вы блокируете {{domain}}, поэтому доступ к этим цепочкам не открывается.',
  shareAlreadyIncluded: 'Уже включено вместе с {{domain}}.',
  shareNotCompanyDomain:
    '{{domain}} не принадлежит компании. Добавьте адрес человека.',
  shareSomeInvalid: 'Исправьте или удалите эти записи.',
  shareLoading: 'Читаем вашу недавнюю почту',
  shareLoadFailed: 'Не удалось прочитать вашу недавнюю почту.',
  shareLoadFailedHelp: 'Попробуйте ещё раз или добавьте компании через поиск.',
  shareEmpty:
    'Недавних писем для выбора нет. Найдите компанию или человека, чтобы добавить.',
  shareSave: 'Сохранить и открыть доступ',
  shareSaveEdit: 'Сохранить',
  shareStarted: 'Доступ открыт',
  shareStartedDescription: '{{items}}: появятся в CRM через несколько минут.',
  shareUpdated: 'Доступ изменён',
  shareRuleDescription:
    'В CRM попадают только эти компании и люди. Цепочки с ними видны целиком.',
  shareEditRules: 'Изменить',
  select: 'Выбрать',
  mergeLeavingCompanies: 'Компании',
  mergeLeavesCompany: '{{name}} покинет компанию {{company}}',
};
