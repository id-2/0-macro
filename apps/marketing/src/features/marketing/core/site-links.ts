import { OPEN } from './availability';

/** One source for the links in the header, its menus, the footer and the home. */

export const SIGNUP_PATH = '/app/signup';
export const LOGIN_PATH = '/app/login';
export const DOCS_PATH = '/docs';
export const CHANGELOG_PATH = '/changelog';
export const GITHUB_URL = 'https://github.com/rox-one/rox';

export type SiteIconName =
  | 'agent'
  | 'calendar'
  | 'call'
  | 'canvas'
  | 'chat'
  | 'code'
  | 'connect'
  | 'crm'
  | 'database'
  | 'doc'
  | 'drive'
  | 'form'
  | 'help'
  | 'link'
  | 'lock'
  | 'mail'
  | 'routine'
  | 'search'
  | 'start'
  | 'table'
  | 'task'
  | 'team';

export type ProductLink = {
  icon: SiteIconName;
  title: string;
  description: string;
  /** Without an address the entry is text marked «Скоро». */
  href?: string;
};

export const PRODUCT_GROUPS: readonly {
  title: string;
  items: readonly ProductLink[];
}[] = [
  {
    title: 'Общение',
    items: [
      {
        icon: 'mail',
        title: 'Почта',
        description: 'Все ящики в одном окне',
        href: '/email',
      },
      {
        icon: 'chat',
        title: 'Чаты',
        description: 'Каналы и личные сообщения',
        href: '/channels',
      },
      {
        icon: 'call',
        title: 'Звонки',
        description: 'С записью и расшифровкой',
        href: '/calls',
      },
      {
        icon: 'calendar',
        title: 'Календарь',
        description: 'Встречи и ссылки для записи',
        href: '/calendar',
      },
    ],
  },
  {
    title: 'Работа',
    items: [
      {
        icon: 'task',
        title: 'Задачи',
        description: 'Свои, командные и для агентов',
        href: '/tasks',
      },
      {
        icon: 'doc',
        title: 'Документы',
        description: 'Совместная правка и упоминания',
        href: '/documents',
      },
      {
        icon: 'canvas',
        title: 'Доски',
        description: 'Схемы и наброски',
        href: '/canvas',
      },
      {
        icon: 'drive',
        title: 'Диск',
        description: 'Файлы и папки команды',
        href: '/drive',
      },
    ],
  },
  {
    title: 'Данные',
    items: [
      {
        icon: 'crm',
        title: 'CRM',
        description: 'Клиенты из переписки и сделки',
        href: '/crm',
      },
      {
        icon: 'database',
        title: 'Базы данных',
        description: 'Любые записи и свойства',
        href: '/databases',
      },
      {
        icon: 'table',
        title: 'Таблицы',
        description: 'Расчёты рядом с документами',
        href: '/spreadsheets',
      },
      {
        icon: 'form',
        title: 'Формы',
        description: 'Ответы сразу в базе',
        href: '/forms',
      },
    ],
  },
  {
    title: 'Агенты',
    items: [
      {
        icon: 'agent',
        title: 'Агенты',
        description: 'Работают в чатах и задачах',
        href: '/agents',
      },
      {
        icon: 'routine',
        title: 'Рутины',
        description: 'Запуск по расписанию и событию',
        href: '/routines',
      },
      {
        icon: 'connect',
        title: 'Свой ИИ',
        description: 'Подключение по MCP',
        href: OPEN.mcp ? '/docs/AI/mcp/overview' : undefined,
      },
      {
        icon: 'search',
        title: 'Поиск',
        description: 'По всему, к чему есть доступ',
        href: '/docs/product/search',
      },
    ],
  },
];

export type SiteLink = {
  title: string;
  /** A planned page has no address yet: it is shown as text marked «Скоро». */
  href?: string;
  description?: string;
};

/** The page always opens Rox in the browser; the apps join it once published. */
export const DOWNLOAD_LINK = {
  title:
    OPEN.installers.length || OPEN.phoneApps.length ? 'Скачать' : 'Приложения',
  href: '/download',
};

export const MAIN_LINKS: readonly (SiteLink & { href: string })[] = [
  { title: 'Агенты', href: '/agents' },
  { title: 'Разработчикам', href: '/sdk' },
  { title: 'Документация', href: DOCS_PATH },
  { title: 'Тарифы', href: '/pricing' },
];

export const RESOURCE_LINKS: readonly SiteLink[] = [
  {
    title: 'Что нового',
    href: CHANGELOG_PATH,
    description: 'Журнал изменений',
  },
  { title: 'Каталог', description: 'Данные об ИИ и расширения' },
  {
    ...DOWNLOAD_LINK,
    description: 'В браузере, на компьютере и телефоне',
  },
  {
    title: 'Поддержка',
    href: '/docs/support',
    description: 'Ответы и связь с нами',
  },
];

export const FOOTER_GROUPS: readonly {
  title: string;
  links: readonly SiteLink[];
}[] = [
  {
    title: 'Продукт',
    links: [
      { title: 'Почта', href: '/email' },
      { title: 'Чаты', href: '/channels' },
      { title: 'Задачи', href: '/tasks' },
      { title: 'Документы', href: '/documents' },
      { title: 'Звонки', href: '/calls' },
      { title: 'CRM', href: '/crm' },
      { title: 'Агенты', href: '/agents' },
      { title: 'Тарифы', href: '/pricing' },
    ],
  },
  {
    title: 'Ресурсы',
    links: [
      { title: 'Документация', href: DOCS_PATH },
      { title: 'Переход на Rox', href: '/docs/switch-to-macro' },
      { title: 'Что заменяет Rox', href: '/replace-apps' },
      { title: 'Что нового', href: CHANGELOG_PATH },
      DOWNLOAD_LINK,
      { title: 'Поддержка', href: '/docs/support' },
    ],
  },
  {
    title: 'Разработчикам',
    links: [
      { title: 'SDK', href: '/sdk' },
      {
        title: 'Подключение по MCP',
        href: OPEN.mcp ? '/docs/AI/mcp/overview' : undefined,
      },
      { title: 'GitHub в Rox', href: '/github' },
      { title: 'Навыки', href: '/skills' },
      { title: 'Исходный код', href: GITHUB_URL },
    ],
  },
  {
    title: 'Направления',
    links: [
      { title: 'Rox One', href: '/' },
      { title: 'Rox Computer', href: 'https://rox.computer' },
      { title: 'Rox Directory' },
      { title: 'Rox Security' },
      { title: 'Rox Media' },
      { title: 'Rox Ventures', href: 'https://rox.ventures' },
    ],
  },
  {
    title: 'Компания',
    links: [
      { title: 'Безопасность', href: '/docs/security' },
      { title: 'Партнёрам', href: '/partners' },
      { title: 'Условия', href: '/terms' },
      { title: 'Конфиденциальность', href: '/privacy' },
      { title: 'Все документы', href: '/legal' },
    ],
  },
];

/** Links that leave the website open in a new tab. */
export const isExternal = (href: string) => /^https?:/.test(href);
