/** Rules of the access policy: their shape, readable names and comparison. */

export const LEVELS = [
  ['base', 'Базовый'],
  ['plan', 'Тариф'],
  ['type', 'Тип'],
  ['category', 'Категория'],
  ['group', 'Группа'],
  ['account', 'Аккаунт'],
  ['user', 'Пользователь'],
  ['key', 'Ключ'],
] as const;
export const ACCESS = [
  ['', 'Не менять доступ'],
  ['deny', 'Запретить'],
  ['free', 'Бесплатный'],
  ['included', 'Входит в тариф'],
  ['paid', 'Платный'],
] as const;
export const SCOPES = [
  ['channel', 'Канал'],
  ['account', 'Аккаунт'],
  ['profile', 'Профиль'],
  ['key', 'Ключ'],
  ['team', 'Команда'],
  ['workspace', 'Рабочее пространство'],
  ['model', 'Модель'],
] as const;
export const PERIODS = [
  ['concurrent', 'Одновременно'],
  ['minute', 'Минута'],
  ['5h', '5 часов'],
  ['day', 'День'],
  ['week', 'Неделя'],
  ['month', 'Месяц'],
] as const;
export const METRICS = [
  ['requests', 'Запросы'],
  ['tokens', 'Токены'],
  ['budgetMicroUsd', 'Бюджет в микро-USD'],
] as const;

export type RuleLimit = {
  scope?: string;
  id?: string | null;
  period: string;
  metric: string;
  value: number | string;
  [name: string]: unknown;
};
export type PolicyRule = {
  id?: string;
  level?: string;
  subject?: string;
  account_id?: string | null;
  access?: string | null;
  channel?: string | null;
  model?: string | null;
  family?: string | null;
  starts_at?: string | null;
  ends_at?: string | null;
  priority?: number;
  mandatory?: boolean;
  limits?: RuleLimit[];
  [name: string]: unknown;
};
export type PolicyDocument = { rules?: PolicyRule[]; [name: string]: unknown };

type Named = readonly (readonly [string, string])[];

const nameIn = (names: Named, value: string): string =>
  names.find(([name]) => name === value)?.[1] ?? value;

export const levelName = (level: string) => nameIn(LEVELS, level);

const LIMIT_WORDS: Readonly<Record<string, string | undefined>> = {
  inherit: 'как на уровне выше',
  deny: 'запрещено',
  unlimited: 'без ограничения',
};

/** One limit in words: 0, "inherited" and "unlimited" stay different. */
export function describeLimit(limit: RuleLimit): string {
  const isBudget =
    limit.metric === 'budgetMicroUsd' && typeof limit.value === 'number';
  const amount =
    typeof limit.value === 'number'
      ? isBudget
        ? `${(limit.value / 1_000_000).toLocaleString('ru-RU', { maximumFractionDigits: 6 })} $`
        : limit.value.toLocaleString('ru-RU')
      : (LIMIT_WORDS[limit.value] ?? limit.value);
  const metric = isBudget ? 'Бюджет' : nameIn(METRICS, limit.metric);
  const scope = nameIn(SCOPES, limit.scope ?? 'channel');
  return `${metric}, ${nameIn(PERIODS, limit.period).toLowerCase()}, ${scope.toLowerCase()}: ${amount}`;
}

const DATE = new Intl.DateTimeFormat('ru-RU', {
  dateStyle: 'medium',
  timeStyle: 'short',
  timeZone: 'UTC',
});

function dateWords(value: string): string {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : `${DATE.format(date)} UTC`;
}

/** Whom a rule is about. A key belongs to the account that pays for it. */
export function describeSubject(rule: PolicyRule): string | undefined {
  if (!rule.subject) return rule.account_id ?? undefined;
  return rule.account_id && rule.account_id !== rule.subject
    ? `${rule.subject}, аккаунт ${rule.account_id}`
    : rule.subject;
}

/** What a rule does and where it applies, one line per part. */
export function describeRule(rule: PolicyRule): string[] {
  return [
    ...(rule.channel ? [`Канал: ${rule.channel}`] : []),
    ...(rule.model ? [`Модель: ${rule.model}`] : []),
    ...(rule.family ? [`Семейство моделей: ${rule.family}`] : []),
    ...(rule.starts_at ? [`Начало: ${dateWords(rule.starts_at)}`] : []),
    ...(rule.ends_at ? [`Конец: ${dateWords(rule.ends_at)}`] : []),
    ...(rule.priority ? [`Приоритет: ${rule.priority}`] : []),
    ...(rule.mandatory ? ['Обязательное'] : []),
    ...(rule.access ? [`Доступ: ${nameIn(ACCESS, rule.access)}`] : []),
    ...(rule.limits ?? []).map(describeLimit),
  ];
}

const PERSONAL_LEVELS: readonly (string | undefined)[] = [
  'account',
  'user',
  'key',
];

/**
 * Personal rules an edit takes out, by id. The server puts a missing personal
 * rule back unless the command names it, so a removal has to be explicit.
 */
export function removedPersonalRules(
  before: PolicyDocument,
  after: PolicyDocument
): string[] {
  return comparePolicies(before, after).removed.flatMap((rule) =>
    rule.id && PERSONAL_LEVELS.includes(rule.level) ? [rule.id] : []
  );
}

/** A personal rule whose owner changed: the server refuses such an edit. */
export function reassignedPersonalRule(
  before: PolicyDocument,
  after: PolicyDocument
): string | undefined {
  return comparePolicies(before, after).changed.find(
    (change) =>
      PERSONAL_LEVELS.includes(change.before.level) &&
      (change.before.level !== change.after.level ||
        change.before.subject !== change.after.subject ||
        (change.before.account_id ?? null) !==
          (change.after.account_id ?? null))
  )?.after.id;
}

export type RulesDifference = {
  added: PolicyRule[];
  removed: PolicyRule[];
  changed: { before: PolicyRule; after: PolicyRule }[];
  /** Parts other than the rules (models, groups, time zone) also differ. */
  otherParts: boolean;
};

/** Key order carries no meaning, so it must not read as a change. */
function canonical(value: unknown): string {
  return JSON.stringify(value, (_key, item: unknown) =>
    item && typeof item === 'object' && !Array.isArray(item)
      ? Object.fromEntries(
          Object.entries(item).toSorted(([a], [b]) => (a < b ? -1 : 1))
        )
      : item
  );
}

/** Compares two policy versions rule by rule, matched by the rule id. */
export function comparePolicies(
  before: PolicyDocument,
  after: PolicyDocument
): RulesDifference {
  const { rules: beforeRules = [], ...beforeRest } = before;
  const { rules: afterRules = [], ...afterRest } = after;
  const previous = new Map(beforeRules.map((rule) => [rule.id, rule]));
  const kept = new Set(afterRules.map((rule) => rule.id));
  return {
    added: afterRules.filter((rule) => !previous.has(rule.id)),
    removed: beforeRules.filter((rule) => !kept.has(rule.id)),
    changed: afterRules.flatMap((rule) => {
      const old = previous.get(rule.id);
      return old && canonical(old) !== canonical(rule)
        ? [{ before: old, after: rule }]
        : [];
    }),
    otherParts: canonical(beforeRest) !== canonical(afterRest),
  };
}
