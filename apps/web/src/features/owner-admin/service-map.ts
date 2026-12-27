import { z } from 'zod';
import type { PluralForms } from './present';

const stateSchema = z.enum([
  'available',
  'degraded',
  'failing',
  'idle',
  'unknown',
]);
export type ServiceState = z.infer<typeof stateSchema>;

const metric = z.number().nullish();
const moment = z.string().nullish();

const scenarioSchema = z.object({
  id: z.string(),
  state: stateSchema.catch('unknown'),
  source: z.string().nullish(),
  reason: z.string().nullish(),
  unit: z.string().nullish(),
  operations: metric,
  errors: metric,
  refused: metric,
  unconfirmed: metric,
  pending: metric,
  people: metric,
  workspaces: metric,
  p50_ms: metric,
  p95_ms: metric,
  oldest_pending_at: moment,
  last_ok_at: moment,
  last_error_at: moment,
});
export type Scenario = z.infer<typeof scenarioSchema>;

const rowSchema = z.object({
  service: z.string(),
  // Absent from a server older than this page: unknown, never a failure.
  status: stateSchema.catch('unknown'),
  scenarios: z.array(scenarioSchema).catch([]),
  observed: z
    .object({ state: z.string().nullish(), detail: z.string().nullish() })
    .nullish(),
  errors_24h: metric,
  queue: z
    .object({
      state: z.string().nullish(),
      pending: metric,
      oldest_age_secs: metric,
    })
    .nullish(),
  supported_commands: z
    .array(
      z.object({ id: z.string().nullish(), executor: z.string().nullish() })
    )
    .nullish(),
});
export type ServiceRow = z.infer<typeof rowSchema>;

const incidentSchema = z.object({
  place: z.string(),
  code: z.string().nullish(),
  account_id: z.string().nullish(),
  username: z.string().nullish(),
  team_id: z.string().nullish(),
  team_name: z.string().nullish(),
  errors: z.number(),
  last_at: z.string(),
});

export const incidentsSchema = z.object({
  items: z.array(incidentSchema).default([]),
  truncated: z.boolean().default(false),
  covered_places: z.array(z.string()).default([]),
  unknown: z.string().nullish(),
});
export type Incidents = z.infer<typeof incidentsSchema>;

export const serviceMapSchema = z.object({
  rows: z.array(rowSchema).default([]),
  gaps: z.array(z.string()).default([]),
  incidents: incidentsSchema.nullish(),
  window_hours: z.number().nullish(),
  generated_at: z.string().nullish(),
});
export type ServiceMap = z.infer<typeof serviceMapSchema>;

export const STATE_VIEW: Record<
  ServiceState,
  { label: string; explain: string; badge: string }
> = {
  failing: {
    label: 'Сбой',
    explain: 'За период были ошибки и ни одной удачной операции.',
    badge: 'owner-badge-danger',
  },
  degraded: {
    label: 'Есть ошибки',
    explain: 'Операции проходят, но часть закончилась ошибкой.',
    badge: 'owner-badge-warn',
  },
  available: {
    label: 'Работает',
    explain: 'За период есть удачные операции, ошибок не записано.',
    badge: 'owner-badge-ok',
  },
  idle: {
    label: 'Не использовался',
    explain:
      'Источник прочитан, но операций за период не было. Судить о работе не по чему.',
    badge: 'owner-badge-quiet',
  },
  unknown: {
    label: 'Нет данных',
    explain:
      'Работа сервиса не записывается в базу, или источник не прочитан. Это не сбой.',
    badge: 'owner-badge-quiet',
  },
};

/** Worst first, so a problem is never below the fold. */
export const STATE_ORDER: readonly ServiceState[] = [
  'failing',
  'degraded',
  'available',
  'idle',
  'unknown',
];

const SERVICE_LABELS: Record<string, string> = {
  auth: 'Вход и аккаунты',
  teams: 'Команды',
  files: 'Диск и документы',
  mail: 'Почта',
  calendar: 'Календарь',
  tasks: 'Задачи',
  passwords: 'Пароли',
  calls: 'Звонки',
  comms: 'Чат и уведомления',
  agents: 'ИИ и агенты',
  api: 'API',
  search: 'Поиск',
  integrations: 'Интеграции и плагины',
  gateway: 'Шлюз моделей',
  infra: 'Серверы и хранилище',
};
export const serviceLabel = (id: string) => SERVICE_LABELS[id] ?? id;

const SCENARIO_LABELS: Record<string, string> = {
  'auth.signin': 'Вход в аккаунт',
  'auth.app_open': 'Открытие приложения',
  'teams.invites': 'Приглашения в команду',
  'mail.receive_imap': 'Получение почты по IMAP',
  'mail.receive_gmail': 'Получение почты Gmail',
  'mail.receive_outlook': 'Получение почты Outlook',
  'mail.receive_rox': 'Получение почты на адреса Rox',
  'mail.receive': 'Получение почты',
  'mail.send': 'Отправка почты',
  'mail.import': 'Загрузка старой почты',
  'calendar.sync': 'Синхронизация календарей',
  'calendar.events': 'Изменение событий',
  'calendar.reminders': 'Напоминания о событиях',
  'tasks.created': 'Создание задач',
  'tasks.reminders': 'Напоминания о задачах',
  'files.documents': 'Изменение документов',
  'files.uploads': 'Загрузка файлов',
  'passwords.usage': 'Действия с паролями',
  'agents.model_calls': 'Обращения к моделям',
  'agents.sessions': 'Сессии агентов',
  'agents.routines': 'Запуски автоматизаций',
  'api.completions': 'Ответы моделей через API',
  'api.webhooks': 'Доставка вебхуков',
  'calls.finished': 'Завершённые звонки',
  'calls.active': 'Начатые звонки',
  'comms.messages': 'Сообщения в чате',
  'comms.push': 'Push-уведомления',
  'comms.whatsapp': 'Отправка в WhatsApp',
  'search.queries': 'Поисковые запросы',
  'search.indexing': 'Обновление индекса',
  'gateway.sources': 'Источники моделей',
  'gateway.requests': 'Запросы через шлюз',
  'integrations.imports': 'Импорт из сервисов',
  'integrations.plugins': 'Установка и смена плагинов',
  'infra.hosts': 'Нагрузка серверов',
};
export const scenarioLabel = (id: string) => SCENARIO_LABELS[id] ?? id;

const UNITS: Record<string, PluralForms> = {
  signins: ['вход', 'входа', 'входов'],
  people: ['человек', 'человека', 'человек'],
  invites: ['приглашение', 'приглашения', 'приглашений'],
  sync_rounds: ['поток почты', 'потока почты', 'потоков почты'],
  messages: ['сообщение', 'сообщения', 'сообщений'],
  imports: ['загрузка', 'загрузки', 'загрузок'],
  calendars_synced: ['календарь', 'календаря', 'календарей'],
  events_changed: ['событие', 'события', 'событий'],
  reminders: ['напоминание', 'напоминания', 'напоминаний'],
  tasks: ['задача', 'задачи', 'задач'],
  documents_changed: ['документ', 'документа', 'документов'],
  uploads: ['файл', 'файла', 'файлов'],
  actions: ['действие', 'действия', 'действий'],
  model_calls: ['обращение', 'обращения', 'обращений'],
  sessions: ['сессия', 'сессии', 'сессий'],
  runs: ['запуск', 'запуска', 'запусков'],
  deliveries: ['доставка', 'доставки', 'доставок'],
  calls: ['звонок', 'звонка', 'звонков'],
  pushes: ['уведомление', 'уведомления', 'уведомлений'],
  sources: ['источник', 'источника', 'источников'],
  plugin_changes: ['изменение', 'изменения', 'изменений'],
};
const ANY_UNIT: PluralForms = ['операция', 'операции', 'операций'];
export const unitForms = (unit: string | null | undefined): PluralForms =>
  UNITS[unit ?? ''] ?? ANY_UNIT;

const REASON_LABELS: Record<string, string> = {
  not_recorded: 'Rox пока не записывает эти операции.',
  outside_database:
    'Данные есть только у самого сервиса. Смотрите раздел «Сервер и Grafana».',
  source_missing: 'В базе нет таблицы, из которой читается показатель.',
  too_slow: 'Запрос не уложился в отведённое время. Выберите период короче.',
};
export const reasonLabel = (reason: string | null | undefined) =>
  REASON_LABELS[reason ?? ''] ?? 'Причина не указана.';

const CODE_LABELS: Record<string, string> = {
  failed: 'Ошибка выполнения',
  error: 'Ошибка синхронизации',
  reauth_required: 'Нужно подключить заново',
  imap_reauth: 'IMAP: нужно войти заново',
  gmail_reauth: 'Gmail: нужно войти заново',
  outlook_reauth: 'Outlook: нужно войти заново',
  imap_sync: 'IMAP: ошибка синхронизации',
  gmail_sync: 'Gmail: ошибка синхронизации',
  outlook_sync: 'Outlook: ошибка синхронизации',
  permanently_failed: 'Получатель отказал',
  exhausted: 'Попытки доставки закончились',
  upstream_unavailable: 'Сервис входа не ответил',
};
export const codeLabel = (code: string | null | undefined) =>
  code ? (CODE_LABELS[code] ?? code) : 'Код не записан';

/** Errors over the scenarios that record them; `undefined` when none does. */
export function measuredErrors(row: ServiceRow): number | undefined {
  const counts = row.scenarios.flatMap(({ errors }) => errors ?? []);
  if (counts.length === 0) return undefined;
  return counts.reduce((sum, value) => sum + value, 0);
}

/** The latest moment any scenario was seen working or failing. */
export function lastObservation(row: ServiceRow): string | undefined {
  return row.scenarios
    .flatMap(({ last_ok_at, last_error_at }) => [last_ok_at, last_error_at])
    .filter((value): value is string => !!value)
    .sort((a, b) => Date.parse(b) - Date.parse(a))[0];
}
