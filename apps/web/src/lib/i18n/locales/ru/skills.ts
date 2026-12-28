export default {
  title: 'Навыки',
  subtitle:
    'Инструкции, по которым агенты и автоматизации выполняют подходящие задачи.',
  loading: 'Загрузка навыков…',
  loadError: 'Не удалось загрузить навыки.',
  saveError: 'Не удалось сохранить изменения навыка.',
  toggleError:
    'Не удалось включить или выключить навык. Прежнее состояние сохранено.',
  bindingError: 'Не удалось изменить привязку.',
  retry: 'Повторить',
  backToCatalog: 'Назад к каталогу',

  tabsLabel: 'Фильтр навыков',
  tabAll: 'Все',
  tabEnabled: 'Включённые',
  tabStarter: 'Стартовые',
  tabPersonal: 'Личные',
  tabTeam: 'Командные',

  searchPlaceholder: 'Поиск навыков…',
  actionNewSkill: 'Новый навык',
  actionForkStarter: 'Создать свою копию',
  actionForkSkill: 'Создать копию',
  actionNewRevision: 'Изменить',
  actionArchive: 'Архивировать',
  actionCancel: 'Отмена',
  actionCreate: 'Создать навык',
  actionCreateFork: 'Создать копию',
  actionPublish: 'Опубликовать версию',

  scopeSystem: 'Стартовый',
  scopePersonal: 'Личный',
  scopeTeam: 'Командный',
  scopeExtension: 'Из расширения',

  statusEnabled: 'Включён',
  statusDisabled: 'Выключен',
  toggleAriaLabel: 'Включить или выключить «{{title}}»',

  revisionBadge: 'Версия {{version}}',
  bindingsCount: {
    one: '{{count}} привязка',
    few: '{{count}} привязки',
    many: '{{count}} привязок',
    other: '{{count}} привязки',
  },

  emptyTitle: 'Подходящих навыков нет',
  emptyDescription: 'Измените фильтр или поиск либо создайте новый навык.',

  inspectorEmptyTitle: 'Выберите навык',
  inspectorEmptyDescription:
    'Здесь появятся его инструкции, версии и места, где он используется.',
  sectionInstructions: 'Инструкции',
  sectionRevisions: 'Версии',
  sectionBindings: 'Где используется',

  forkedFromBadge: 'Копия',
  copyDigestLabel: 'Скопировать контрольную сумму SHA-256',
  revisionMeta: 'Автор: {{author}}',

  bindingsEmpty:
    'Не закреплён ни за одним агентом или автоматизацией. Rox всё равно может выбрать его сам, когда он подходит к задаче.',
  bindingTargetKindLabel: 'К чему привязать',
  bindingTargetIdLabel: 'ID агента или автоматизации',
  bindingTargetIdPlaceholder: '00000000-0000-0000-0000-000000000000',
  bindingRevisionLabel: 'Версия',
  bindingRevisionLatest: 'Последняя: версия {{version}}',
  bindingAddButton: 'Закрепить',
  bindingRemoveButton: 'Отвязать',
  targetAgent: 'Агент',
  targetRoutine: 'Автоматизация',
  targetTeammate: 'ИИ-напарник',

  dialogCreateTitle: 'Новый навык',
  dialogForkTitle: 'Своя копия навыка',
  dialogEditTitle: 'Новая версия навыка',
  fieldScopeLabel: 'Кому доступен',
  fieldTeamIdLabel: 'ID команды',
  fieldTeamIdPlaceholder: '00000000-0000-0000-0000-000000000000',
  fieldTitleLabel: 'Название',
  fieldTitlePlaceholder: 'Разбор эскалаций клиентов',
  fieldSlugLabel: 'Слаг',
  fieldSlugPlaceholder: 'customer-escalation-triage',
  fieldDescriptionLabel: 'Краткое описание',
  fieldDescriptionPlaceholder: 'Когда и как агентам применять этот навык.',
  fieldTagsLabel: 'Теги',
  fieldTagsPlaceholder: 'поддержка, разбор, эскалации',
  fieldMarkdownLabel: 'Инструкции',
  fieldMarkdownPlaceholder:
    '# Цель\nОпишите шаги, которые должен выполнить агент…',

  shownCount: '{{shown}} из {{total}}',
  numberHint:
    'Номер — это место в текущем списке, а не рейтинг. При смене фильтра нумерация начинается заново.',
  explainSystem:
    'Встроен в Rox, доступен только для чтения. Чтобы изменить, создайте свою копию.',
  explainPersonal: 'Ваш личный: видите и меняете его только вы.',
  explainTeam: 'Общий для команды, которой он принадлежит.',
  explainExtension:
    'Поставляется вместе с расширением, доступен только для чтения. Чтобы изменить, создайте свою копию.',
  explainRevision:
    'Версия — это порядковый номер сохранённого текста. Каждая публикация добавляет следующую версию, прежние не меняются.',
  effectOn:
    'Включён для вас. Rox выбирает этот навык, когда он подходит к задаче, а агенты и автоматизации из списка ниже получают его всегда. Выключение действует только на вас: навык сразу перестанет к ним попадать, а привязки сохранятся.',
  effectOff:
    'Выключен для вас. Ваши агенты и автоматизации не получают этот навык, даже если он за ними закреплён. Привязки сохранены и снова заработают, когда вы его включите.',
  hiddenByTab:
    'Этот навык не входит в раздел «{{tab}}». Он остаётся открытым, чтобы вы могли закончить работу с ним.',
  hiddenBySearch:
    'Этот навык не подходит под поиск. Он остаётся открытым, чтобы вы могли закончить работу с ним.',
  showInList: 'Показать в списке',
  emptyTabTitle: 'В разделе «{{tab}}» пусто',
  emptySearchTitle: 'Ничего не найдено',
  clearFilters: 'Показать все навыки',
  detailError: 'Не удалось загрузить этот навык.',
  readingTranslation: 'Перевод',
  readingOriginal: 'Оригинал',
  readingLabel: 'Какой текст показать',
  translationNote:
    'Перевод для чтения. Агенты выполняют оригинал на английском, он не изменён.',
  summaryNote:
    'Краткое изложение для чтения. Агенты выполняют полный оригинал на английском, он не изменён.',
  outdatedNote: 'Для этой версии ещё нет перевода, поэтому показан оригинал.',
  copyInstructions: 'Скопировать инструкции в оригинале',
  viewingRevision: 'Показана версия {{version}}. Текущая — версия {{latest}}.',
  backToLatest: 'Показать текущую версию',
  viewRevision: 'Показать версию {{version}}',
  viewRevisionShort: 'Показать',
  currentRevision: 'Текущая',
  authorSystem: 'Rox',
  authorYou: 'вы',
  technicalDetails: 'Технические сведения',
  techSlug: 'Слаг',
  techSlugHint: 'Короткое имя, по которому агент вызывает навык.',
  techRevision: 'Номер версии',
  techDigest: 'Контрольная сумма SHA-256',
  techDigestHint:
    'Подтверждает, что текст не менялся после публикации версии. По ней проверяются привязки.',
  techSkillId: 'ID навыка',
  techTags: 'Теги',
  techFrontmatter: 'Свойства в файле',
  bindingUnknownTarget: 'Нет в ваших списках',
  bindingBehind: 'Доступна версия {{latest}}',
  bindingUpdate: 'Обновить до версии {{latest}}',
  bindingRemoveLabel: 'Отвязать от «{{name}}»',
  bindingAddTitle: 'Закрепить за агентом или автоматизацией',
  bindingAddHint:
    'Закреплённый навык подключается всегда и остаётся на выбранной версии, пока вы не обновите привязку. Это работает для автоматизаций и агентов, которые выполняются в Rox. Агенты в Cursor и на вашем компьютере привязки не читают.',
  bindingIgnored:
    'Привязка не действует: закреплённые навыки читают только автоматизации и агенты, которые выполняются в Rox.',
  bindingChooseAgent: 'Выберите агента',
  bindingChooseRoutine: 'Выберите автоматизацию',
  bindingNoneAgent:
    'Нет выполняемых в Rox агентов, за которыми его ещё можно закрепить.',
  bindingNoneRoutine: 'Нет автоматизаций, за которыми его ещё можно закрепить.',
  bindingEnterId: 'Указать ID вручную',
  bindingPickFromList: 'Выбрать из списка',
  bindingTargetsError:
    'Не удалось загрузить агентов и автоматизации. Можно указать ID вручную.',
  bindingUnnamedRoutine: 'Автоматизация без названия',
  scopePersonalOption: 'Только мне',
  scopeTeamOption: 'Команде',
  fieldTeamLabel: 'Команда',
  fieldTeamPlaceholder: 'Выберите команду',
  fieldTeamNone:
    'Вы пока не состоите в команде, поэтому навык может быть только личным.',
  fieldSlugHint:
    'Короткое имя латиницей, по которому агенты вызывают навык. Если оставить пустым, будет «{{slug}}».',
  fieldSlugHintEmpty:
    'Короткое имя из латинских букв, цифр и дефисов, по которому агенты вызывают навык. Если оставить пустым, составится из названия.',
  fieldSlugRequired:
    'Из этого названия нельзя составить слаг. Введите его сами.',
  fieldDescriptionHint: 'По нему Rox решает, когда применить навык.',
  fieldTagsHint: 'Через запятую.',
  fieldMarkdownHint:
    'Обычный текст с разметкой Markdown: «# » — заголовок, «- » — пункт списка, **две звёздочки** — жирный, `обратные кавычки` — названия инструментов и код.',
  writeTab: 'Текст',
  previewTab: 'Просмотр',
  previewEmpty: 'Напишите инструкции, чтобы посмотреть их оформление.',
  forkOriginalNote:
    'В копию попадают инструкции в оригинале, без изменений. Их можно отредактировать до сохранения.',
  editNote:
    'Сохранение публикует новую версию. Закреплённые агенты и автоматизации остаются на своей, пока вы не обновите привязку.',
  copyTitle: '{{title}} (копия)',
};
