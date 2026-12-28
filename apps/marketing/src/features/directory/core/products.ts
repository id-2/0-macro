/** `soon` is being prepared for launch; a launch of `planned` has no date. */
export const STATES = { soon: 'Скоро', planned: 'В планах' } as const;

export interface Product {
  name: string;
  kind: string;
  text: string;
  /** What the reader leaves with. */
  outcome: string;
  /** A limit the reader should know before relying on the product. */
  limit: string;
  state: keyof typeof STATES;
  /** Planned address. It does not open yet, so it is never a link. */
  address: string;
}

export interface ProductGroup {
  title: string;
  text: string;
  products: Product[];
}

export const PRODUCT_GROUPS: ProductGroup[] = [
  {
    title: 'Открытые материалы',
    text: 'Сравнения, сводки, опыты и практика для всех.',
    products: [
      {
        name: 'Benchmarking',
        kind: 'Рейтинг и испытания',
        text: 'Дадим моделям одинаковые задания и сравним результат, время и расходы. Опубликуем методику и ограничения, чтобы вы проверили выбор на своей работе.',
        outcome: 'Сравнение моделей на общих заданиях с методикой',
        limit:
          'Опубликованных сравнений пока нет. Связь Rox с моделями, которые она продаёт, укажем рядом с методикой.',
        state: 'planned',
        address: 'rox.directory/benchmarking',
      },
      {
        name: 'Statistics',
        kind: 'Сводная аналитика',
        text: 'Соберём общую картину работы Rox: чем пользуются, к чему возвращаются и сколько это стоит. Отделим устойчивую практику от разового интереса.',
        outcome: 'Сводка использования, повторных запусков и расходов Rox',
        limit:
          'Опубликованных данных пока нет. Малые группы и содержание частных запросов должны быть скрыты.',
        state: 'planned',
        address: 'rox.directory/statistics',
      },
      {
        name: 'Labs',
        kind: 'Витрина экспериментов',
        text: 'Превратим технические идеи в прототипы для вашей проверки. Покажем условия опыта и ограничения, чтобы вы оценили пользу до большого внедрения.',
        outcome: 'Прототип с условиями опыта и способом повторить проверку',
        limit:
          'Labs служит для опытов и не подтверждает, что основной продукт готов.',
        state: 'planned',
        address: 'labs.rox.directory',
      },
      {
        name: 'Academy',
        kind: 'Обучение и практика',
        text: 'Поможем освоить ИИ и агентов на собственной задаче. Пройдём от понятного примера до выполненного задания и разбора ошибок.',
        outcome: 'Выполненное учебное задание и разбор ошибок',
        limit: 'Программы, задания и условия участия ещё определяются.',
        state: 'soon',
        address: 'academy.rox.directory',
      },
    ],
  },
  {
    title: 'Ваши данные',
    text: 'Личный кабинет. Отделён от открытых материалов.',
    products: [
      {
        name: 'Observability',
        kind: 'Кабинет запусков',
        text: 'Покажем, что произошло внутри запуска: какая модель ответила, какой инструмент сработал и где возникла ошибка. Свяжем шаги с поручением, затратами и результатом.',
        outcome: 'История запуска с расходами, ошибками и результатом',
        limit:
          'Список источников, полнота истории и срок хранения ещё определяются.',
        state: 'planned',
        address: 'rox.directory/observability',
      },
      {
        name: 'Profile',
        kind: 'Управляемый профиль',
        text: 'Соберём факты, предпочтения и проекты из выбранных вами источников. Дадим проверить записи, исправить ошибки и решить, что передать следующему агенту.',
        outcome: 'Редактируемый профиль с источниками и правилами передачи',
        limit: 'Передаваться будут только поля, которые вы выбрали.',
        state: 'planned',
        address: 'rox.directory/profile',
      },
    ],
  },
];

/** An example, not a result of any product. */
export const EXAMPLE_ROUTE = [
  {
    step: 'Вопрос',
    text: 'Какую модель проверить для извлечения данных из договора?',
  },
  { step: 'Benchmarking', text: 'Найти задания и ограничения сравнения' },
  {
    step: 'Labs',
    text: 'Повторить согласованный пример в Labs или в своей среде',
  },
  {
    step: 'Academy',
    text: 'Если не хватает навыка, выполнить практическое задание',
  },
];
