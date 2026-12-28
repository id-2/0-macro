export const GROUPS = [
  {
    id: 'bots',
    title: 'Боты',
    text: 'Берут на себя одно повторяющееся дело',
  },
  {
    id: 'agents',
    title: 'Работа агентов',
    text: 'Новые умения, роли и движки для агентов',
  },
  {
    id: 'docs',
    title: 'Документы и данные',
    text: 'Просмотр файлов, заметки, знания, исследования',
  },
  { id: 'dev', title: 'Разработка', text: 'Git, терминалы, сборки, среды' },
  {
    id: 'work',
    title: 'Чат и задачи',
    text: 'Мелочи, которые ускоряют день',
  },
  {
    id: 'connect',
    title: 'Подключения',
    text: 'Сервисы, которыми вы уже пользуетесь',
  },
  {
    id: 'watch',
    title: 'Контроль и расходы',
    text: 'Что делают агенты и сколько это стоит',
  },
  { id: 'look', title: 'Оформление', text: 'Темы, шрифты, иконки, язык' },
] as const;
export type GroupId = (typeof GROUPS)[number]['id'];

export const PLATFORMS = {
  web: 'Веб',
  desktop: 'Компьютер',
  ios: 'iPhone и iPad',
  android: 'Android',
} as const;
export type Platform = keyof typeof PLATFORMS;

/** How far a permission reaches, the weightiest first. */
export const REACHES = {
  computer: 'Ваш компьютер',
  outside: 'За пределами Rox',
  change: 'Вносит изменения',
  read: 'Только чтение',
} as const;
type Reach = keyof typeof REACHES;

const reaching = (reach: Reach) => (text: string) => ({ reach, text });
const computer = reaching('computer');
const outside = reaching('outside');
const change = reaching('change');
const read = reaching('read');

/** The words and the order of the app; a test compares them with it. */
export const PERMISSIONS = {
  'agents.delegate': change('Поручать части работы другим агентам'),
  'attachments.read': read('Читать вложения'),
  'catalog.propose': change(
    'Предлагать расширения в очередь проверки каталога'
  ),
  'computer.control': computer(
    'Управлять компьютером: экраном, мышью и клавиатурой'
  ),
  'connections.manage': outside(
    'Проверять, включать, выключать и отсоединять сервисы'
  ),
  'connections.use': outside('Действовать через подключённые сервисы'),
  'documents.read': read('Читать документы'),
  'documents.write': change('Изменять документы'),
  'files.read': computer('Читать файлы на подключённом компьютере'),
  'files.write': computer(
    'Создавать и изменять файлы на подключённом компьютере'
  ),
  'memory.read': read('Читать память проекта'),
  'memory.write': change('Дополнять и изменять память проекта'),
  'messages.read': read('Читать сообщения и начало запроса в поле ввода'),
  'messages.write': change('Отправлять сообщения в обсуждения'),
  'model.call': change('Отправлять запросы модели ИИ, выбранной в сессии'),
  'network.connect': outside('Обращаться к внешним сайтам'),
  'process.launch': computer('Запускать программы на подключённом компьютере'),
  'profile.read': read('Видеть профиль расширений'),
  'profile.write': change('Предлагать изменения профиля расширений'),
  'projects.read': read('Видеть проекты и сведения о них'),
  'runtimes.read': read('Видеть, какие среды агентов доступны, без их ключей'),
  'secrets.use': outside(
    'Использовать сохранённые ключи для внешних сайтов, не видя их'
  ),
  'sessions.link': change('Связывать сессии агентов с задачами'),
  'sessions.read': read('Читать сессии агентов, их планы и журналы'),
  'sessions.share': change(
    'Открывать доступ к сессиям агентов и закрывать его'
  ),
  'sessions.start': change(
    'Запускать, ответвлять и импортировать сессии агентов'
  ),
  'sessions.write': change('Отвечать в сессиях агентов и переименовывать их'),
  'tasks.read': read('Видеть задачи и сведения о них'),
  'tasks.write': change(
    'Менять задачи: статус, исполнителя и связанные сессии'
  ),
  'ui.split': read('Открывать объект рядом с текущей панелью'),
  'usage.read': read('Видеть расход токенов и стоимость сессий'),
} as const;
export type Permission = keyof typeof PERMISSIONS;

export interface CatalogPackage {
  id: string;
  name: string;
  summary: string;
  description: string;
  group: GroupId;
  /** Key of `Catalog.icons`. */
  icon: string;
  version: string;
  /** Day the version was published, YYYY-MM-DD. */
  updated: string;
  platforms: Platform[];
  permissions: Permission[];
  license: string;
  author: string;
  /** Repository the package was adapted from. */
  basedOn?: string;
  /** Services a bot is made for. */
  services?: string[];
}

export interface Catalog {
  /** In the order of the page: by group, then by name. */
  packages: CatalogPackage[];
  /** SVG path data, 256 by 256. */
  icons: Record<string, string>;
}

export const PACKAGE_TYPES = {
  extension: 'Только расширения',
  bot: 'Только боты',
} as const;
export type PackageType = keyof typeof PACKAGE_TYPES;

export interface CatalogFilter {
  query: string;
  group?: GroupId;
  type?: PackageType;
  platform?: Platform;
  /** Only extensions that ask for no access. */
  free: boolean;
}

/** Package ID as a path segment. Hosting treats a dot as a file extension. */
export const packageSlug = (id: string) => id.replaceAll('.', '-');

export const packagePath = (item: CatalogPackage) =>
  `/plugins/${packageSlug(item.id)}`;

export const groupById = (id: GroupId) =>
  GROUPS.find((group) => group.id === id)!;

/** Reads the filter from the address. Values it does not know are ignored. */
export function parseFilter(search: string): CatalogFilter {
  const params = new URLSearchParams(search);
  const known = <T extends string>(name: string, values: readonly T[]) =>
    values.find((value) => value === params.get(name));
  return {
    query: params.get('q') ?? '',
    group: known(
      'group',
      GROUPS.map((group) => group.id)
    ),
    type: known('type', Object.keys(PACKAGE_TYPES) as PackageType[]),
    platform: known('platform', Object.keys(PLATFORMS) as Platform[]),
    free: params.get('free') === '1',
  };
}

const normalize = (text: string) => text.toLowerCase().replaceAll('ё', 'е');

/**
 * Packages that pass everything but the chosen group. The list of groups shows
 * how many each would have; with the group applied, the others would show zero.
 */
export function matchPackages(
  packages: CatalogPackage[],
  filter: CatalogFilter
): CatalogPackage[] {
  const words = normalize(filter.query).split(/\s+/).filter(Boolean);
  return packages.filter((item) => {
    const text = normalize(
      [
        item.name,
        item.summary,
        item.description,
        item.id,
        groupById(item.group).title,
      ].join(' ')
    );
    return (
      words.every((word) => text.includes(word)) &&
      (!filter.type || (item.group === 'bots') === (filter.type === 'bot')) &&
      (!filter.platform || item.platforms.includes(filter.platform)) &&
      (!filter.free || (item.group !== 'bots' && !item.permissions.length))
    );
  });
}

const RULES = new Intl.PluralRules('ru');
function count(value: number, one: string, few: string, many: string) {
  const rule = RULES.select(value);
  return `${value} ${rule === 'one' ? one : rule === 'few' ? few : many}`;
}

export const countPackages = (value: number) =>
  count(value, 'пакет', 'пакета', 'пакетов');

/** A bot asks for nothing: it gets the channels and services of its owner. */
export const accessSummary = (item: CatalogPackage) =>
  item.group === 'bots'
    ? 'Работает с вашими доступами'
    : item.permissions.length
      ? `Просит ${count(item.permissions.length, 'доступ', 'доступа', 'доступов')}`
      : 'Без доступов';

const REACH_ORDER = Object.keys(REACHES);

export const sortedPermissions = (item: CatalogPackage) =>
  item.permissions
    .map((permission) => PERMISSIONS[permission])
    .sort(
      (a, b) => REACH_ORDER.indexOf(a.reach) - REACH_ORDER.indexOf(b.reach)
    );

export const formatUpdated = (day: string) =>
  new Date(`${day}T00:00:00Z`)
    .toLocaleDateString('ru-RU', {
      day: 'numeric',
      month: 'long',
      year: 'numeric',
      timeZone: 'UTC',
    })
    .replace(/\s*г\.$/, '');
