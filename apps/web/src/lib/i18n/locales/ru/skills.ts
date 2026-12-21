export default {
  title: 'Навыки',
  subtitle:
    'Версии инструкций, переключение на лету и привязки к агентам и рутинам, закреплённые по хешу.',
  loading: 'Загрузка навыков…',
  loadError: 'Не удалось загрузить навыки.',
  saveError: 'Не удалось сохранить изменения навыка.',
  toggleError: 'Не удалось включить или выключить навык.',
  bindingError: 'Не удалось изменить привязку.',
  retry: 'Повторить',
  backToCatalog: 'Назад к каталогу',

  tabsLabel: 'Фильтр навыков',
  tabAll: 'Все',
  tabEnabled: 'Включённые',
  tabStarter: 'Стартовые',
  tabPersonal: 'Личные',
  tabTeam: 'Командные',

  searchPlaceholder: 'Поиск по названию, слагу, тегу или описанию…',
  actionNewSkill: '+ Новый навык',
  actionForkStarter: 'Скопировать стартовый навык',
  actionForkSkill: 'Скопировать навык',
  actionNewRevision: 'Опубликовать версию',
  actionArchive: 'В архив',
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

  revisionBadge: 'v{{version}}',
  bindingsCount: {
    one: '{{count}} привязка',
    few: '{{count}} привязки',
    many: '{{count}} привязок',
    other: '{{count}} привязки',
  },

  emptyTitle: 'Подходящих навыков нет',
  emptyDescription:
    'Измените фильтр или создайте навык с нуля либо из стартового шаблона.',

  inspectorEmptyTitle: 'Выберите навык',
  inspectorEmptyDescription:
    'Здесь видны инструкции, неизменяемые версии с хешем SHA-256 и закреплённые привязки к агентам и рутинам.',
  sectionInstructions: 'Инструкции',
  sectionRevisions: 'История версий',
  sectionBindings: 'Привязки',

  forkedFromBadge: 'Копия навыка',
  copyDigestLabel: 'Скопировать хеш SHA-256',
  revisionMeta: 'Опубликовал {{author}}',

  bindingsEmpty:
    'Этот навык ещё не закреплён ни за агентом, ни за рутиной, ни за напарником.',
  bindingTargetKindLabel: 'Тип цели',
  bindingTargetIdLabel: 'ID или слаг цели',
  bindingTargetIdPlaceholder: 'agent-researcher или routine-daily-brief',
  bindingRevisionLabel: 'Закреплённая версия',
  bindingRevisionLatest: 'Последняя (v{{version}})',
  bindingAddButton: 'Закрепить',
  bindingRemoveButton: 'Отвязать',
  targetAgent: 'Агент',
  targetRoutine: 'Рутина',
  targetTeammate: 'Напарник',

  dialogCreateTitle: 'Новый навык',
  dialogForkTitle: 'Копия стартового навыка',
  dialogEditTitle: 'Новая версия навыка',
  fieldScopeLabel: 'Владелец',
  fieldTeamIdLabel: 'UUID команды',
  fieldTeamIdPlaceholder: '00000000-0000-0000-0000-000000000000',
  fieldTitleLabel: 'Название',
  fieldTitlePlaceholder: 'Разбор эскалаций клиентов',
  fieldSlugLabel: 'Слаг (необязательно)',
  fieldSlugPlaceholder: 'customer-escalation-triage',
  fieldDescriptionLabel: 'Краткое описание',
  fieldDescriptionPlaceholder: 'Когда и как агентам применять этот навык.',
  fieldTagsLabel: 'Теги (через запятую)',
  fieldTagsPlaceholder: 'поддержка, разбор, эскалации',
  fieldMarkdownLabel: 'Инструкции навыка (Markdown)',
  fieldMarkdownPlaceholder:
    '# Цель\nОпишите шаги, которые должен выполнить агент…',
};
