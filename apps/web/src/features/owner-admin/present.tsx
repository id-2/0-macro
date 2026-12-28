import { For, type JSX, Show } from 'solid-js';
import { anyName, modelName, widgetName } from './defaults-names';
import { planName, saleName } from './labels';
import { OwnerUnknown, useOwnerAdmin } from './OwnerAdmin';

const NUMBER = new Intl.NumberFormat('ru-RU');
const COMPACT = new Intl.NumberFormat('ru-RU', {
  notation: 'compact',
  maximumFractionDigits: 1,
});
const PLURAL = new Intl.PluralRules('ru-RU');

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;

/** Forms for 1, 2 to 4, and 5 or more: `['письмо', 'письма', 'писем']`. */
export type PluralForms = readonly [one: string, few: string, many: string];

export function formatCount(value: number): string {
  return NUMBER.format(value);
}

/** Tokens run into the billions; the exact number stays in a title. */
export function formatCompact(value: number): string {
  return COMPACT.format(value);
}

export function plural(value: number, forms: PluralForms): string {
  const category = PLURAL.select(value);
  if (category === 'one') return forms[0];
  return category === 'few' ? forms[1] : forms[2];
}

export function formatCounted(value: number, forms: PluralForms): string {
  return `${formatCount(value)} ${plural(value, forms)}`;
}

export function formatUsd(value: number): string {
  // A small real cost must not read as free.
  const digits = value > 0 && value < 0.01 ? 6 : 2;
  const amount = value.toLocaleString('ru-RU', {
    minimumFractionDigits: 2,
    maximumFractionDigits: digits,
  });
  return `${amount} $`;
}

/** Decimal units, as quotas are sold: 1 ТБ is 10^12 bytes. */
export function formatStorage(bytes: number): string {
  const [size, unit] = bytes >= 1e12 ? [1e12, 'ТБ'] : [1e9, 'ГБ'];
  const amount = (bytes / size).toLocaleString('ru-RU', {
    maximumFractionDigits: 2,
  });
  return `${amount} ${unit}`;
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} мс`;
  if (ms < MINUTE_MS)
    return `${(ms / 1000).toLocaleString('ru-RU', { maximumFractionDigits: 1 })} с`;
  if (ms < HOUR_MS) return `${Math.round(ms / MINUTE_MS)} мин`;
  if (ms < 2 * DAY_MS) return `${Math.round(ms / HOUR_MS)} ч`;
  return `${Math.round(ms / DAY_MS)} дн`;
}

/** Date and time with its zone, or `undefined` for a value that is no date. */
export function formatDateTime(
  value: string,
  timeZone: string
): string | undefined {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return undefined;
  return new Intl.DateTimeFormat('ru-RU', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    timeZone,
    timeZoneName: 'short',
  }).format(date);
}

/**
 * A moment in the console's time zone. The "исходные значения" switch in the
 * header adds the source value next to it.
 */
export function OwnerTime(props: {
  value: string | null | undefined;
  empty?: JSX.Element;
}) {
  const owner = useOwnerAdmin();
  return (
    <Show when={props.value} fallback={props.empty ?? <OwnerUnknown />}>
      {(value) => (
        <>
          <time dateTime={value()} title={value()}>
            {formatDateTime(value(), owner.timezone()) ?? value()}
          </time>
          <OwnerSource value={value()} />
        </>
      )}
    </Show>
  );
}

/** An identifier or a wire value, shown only with the header switch on. */
export function OwnerSource(props: { value: string | null | undefined }) {
  const owner = useOwnerAdmin();
  return (
    <Show when={owner.showSource() && props.value}>
      {(value) => (
        <>
          {' '}
          <code class="owner-source">{value()}</code>
        </>
      )}
    </Show>
  );
}

/** A number, or an explicit "not measured" for a value the source lacks. */
export function OwnerNumber(props: {
  value: number | null | undefined;
  format?: (value: number) => string;
  note?: string;
}) {
  // Wrapped, because a measured 0 is falsy and must still show as 0.
  const measured = () =>
    props.value === null || props.value === undefined
      ? undefined
      : { value: props.value };
  return (
    <Show
      when={measured()}
      fallback={
        <OwnerUnknown
          label="не измеряется"
          note={props.note ?? 'Источник не записывает это значение'}
        />
      }
    >
      {(found) => (
        <span title={formatCount(found().value)}>
          {(props.format ?? formatCount)(found().value)}
        </span>
      )}
    </Show>
  );
}

type DiffRow = { path: string; before: unknown; after: unknown };

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/** Leaves of two values side by side, keyed by their path. */
export function diffRows(before: unknown, after: unknown): DiffRow[] {
  const rows: DiffRow[] = [];
  const walk = (path: string, left: unknown, right: unknown) => {
    if (!isRecord(left) && !isRecord(right)) {
      rows.push({ path, before: left, after: right });
      return;
    }
    const a = isRecord(left) ? left : {};
    const b = isRecord(right) ? right : {};
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)]))
      walk(path ? `${path}.${key}` : key, a[key], b[key]);
  };
  walk('', before, after);
  return rows;
}

const isSame = (row: DiffRow) =>
  JSON.stringify(row.before ?? null) === JSON.stringify(row.after ?? null);

const FIELD_LABELS: Record<string, string> = {
  status: 'Статус',
  state: 'Состояние',
  name: 'Название',
  description: 'Описание',
  enabled: 'Включено',
  limit_amount: 'Лимит',
  allow_free_fallback: 'Переход на бесплатный резерв',
  tier: 'Тариф',
  plan: 'Тариф',
  pool_id: 'Пул',
  account_id: 'Аккаунт',
  team_id: 'Команда',
  role: 'Роль',
  cap_bytes: 'Потолок вклада, байт',
  used_bytes: 'Занято, байт',
  max_members: 'Участников, не больше',
  expires_at: 'Действует до',
  starts_at: 'Действует с',
  revision: 'Версия',
  version: 'Версия',
  priority: 'Приоритет',
  members: 'Участники',
  paused: 'На паузе',
  show_in_all: 'В общей ленте',
  show_in_own: 'В своей вкладке',
  rank: 'Вес в порядке',
  category_slug: 'Категория',
  source_id: 'Источник',
  changed: 'Изменённые поля',
  hidden: 'Скрыт',
  active: 'Доступен',
  position: 'Место',
  group: 'Группа',
  label_ru: 'Название по-русски',
  label_en: 'Название по-английски',
  views: 'Просмотры',
  votes: 'Голоса',
  reactions: 'Реакции',
  scope: 'Охват',
  sale: 'Продажа',
  sale_closed: 'Продажа закрыта',
  benefits: 'Преимущества',
  monthly_price_cents: 'Цена помесячно',
  annual_price_per_month_cents: 'Цена при оплате за год, в месяц',
  max_active_routines: 'Активных автоматизаций, не больше',
  storage_quota_bytes: 'Хранилище на человека',
  area: 'Настройка',
  unavailable: 'Убрано для всех',
  off: 'Выключено, пока человек не включит сам',
  light: 'Начальная светлая тема',
  dark: 'Начальная тёмная тема',
  chat: 'Модель нового чата',
  widgets: 'Виджеты главной',
  published: 'Навык для всех',
  title: 'Название',
  slug: 'Имя для вызова',
  tags: 'Метки',
  sha256: 'Отпечаток текста',
};

/** Fields whose raw value needs its unit or name to be read. */
const FIELD_FORMATS: Readonly<
  Record<string, ((value: unknown) => string | undefined) | undefined>
> = {
  monthly_price_cents: centsText,
  annual_price_per_month_cents: centsText,
  storage_quota_bytes: (value) =>
    typeof value === 'number' ? formatStorage(value) : undefined,
  tier: (value) => (typeof value === 'string' ? planName(value) : undefined),
  sale: (value) => (typeof value === 'string' ? saleName(value) : undefined),
  benefits: (value) => (Array.isArray(value) ? value.join('; ') : undefined),
  tags: (value) => (Array.isArray(value) ? value.join(', ') : undefined),
  hidden: idsText,
  unavailable: idsText,
  off: idsText,
  light: (value) => (typeof value === 'string' ? anyName(value) : undefined),
  dark: (value) => (typeof value === 'string' ? anyName(value) : undefined),
  chat: (value) => (typeof value === 'string' ? modelName(value) : undefined),
  widgets: widgetsText,
};

function centsText(value: unknown): string | undefined {
  return typeof value === 'number' ? formatUsd(value / 100) : undefined;
}

const SKILL_ID = /^[0-9a-f]{8}-[0-9a-f-]{27}$/;

/** Names for ids. Skills have none here, so they are counted. */
function idsText(value: unknown): string | undefined {
  if (!Array.isArray(value)) return undefined;
  if (value.length === 0) return 'ничего';
  const ids = value.map(String);
  return ids.every((id) => SKILL_ID.test(id))
    ? `навыков: ${formatCount(ids.length)}`
    : ids.map(anyName).join(', ');
}

function widgetsText(value: unknown): string | undefined {
  if (!Array.isArray(value)) return undefined;
  const shown = value.filter((widget) => widget?.enabled);
  return shown.map((widget) => widgetName(String(widget.id))).join(', ');
}

function fieldValue(row: DiffRow, value: unknown): string {
  const field = row.path.split('.').at(-1) ?? '';
  return FIELD_FORMATS[field]?.(value) ?? valueText(value);
}

function fieldLabel(path: string): string {
  if (!path) return 'Значение';
  return path
    .split('.')
    .map((part) => FIELD_LABELS[part] ?? part)
    .join(' · ');
}

function valueText(value: unknown): string {
  if (value === undefined) return 'нет';
  if (value === null) return 'не задано';
  if (typeof value === 'boolean') return value ? 'да' : 'нет';
  if (typeof value === 'number') return formatCount(value);
  if (typeof value === 'string') return value || 'пусто';
  return JSON.stringify(value);
}

/** What a command changes, field by field, with the source JSON on request. */
export function OwnerDiff(props: { before: unknown; after: unknown }) {
  const rows = () => diffRows(props.before, props.after);
  const changed = () => rows().filter((row) => !isSame(row));
  const unchanged = () => rows().length - changed().length;
  return (
    <div class="owner-stack">
      <Show
        when={changed().length > 0}
        fallback={
          <p class="owner-note">
            Значения не изменятся. Команда всё равно попадёт в журнал.
          </p>
        }
      >
        <div class="owner-table-scroll">
          <table class="owner-table">
            <thead>
              <tr>
                <th>Что меняется</th>
                <th>Сейчас</th>
                <th>Станет</th>
              </tr>
            </thead>
            <tbody>
              <For each={changed()}>
                {(row) => (
                  <tr>
                    <td>{fieldLabel(row.path)}</td>
                    <td>{fieldValue(row, row.before)}</td>
                    <td>
                      <strong>{fieldValue(row, row.after)}</strong>
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
      <details class="owner-note">
        <summary>Исходные данные · полей без изменений: {unchanged()}</summary>
        <div>
          Сейчас: <code>{JSON.stringify(props.before)}</code>
        </div>
        <div>
          Станет: <code>{JSON.stringify(props.after)}</code>
        </div>
      </details>
    </div>
  );
}
