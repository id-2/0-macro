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

/** What a rule does, one line per effect. Empty when it names no effect. */
export function describeRule(rule: PolicyRule): string[] {
  return [
    ...(rule.access ? [`Доступ: ${nameIn(ACCESS, rule.access)}`] : []),
    ...(rule.limits ?? []).map(describeLimit),
  ];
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
