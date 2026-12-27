import {
  MODEL_PRETTYNAME,
  modelsForPlan,
} from '@core/component/AI/constant/model';
import { useAiBillingPlansQuery } from '@queries/auth/ai-billing';
import { Button } from '@ui/components/Button';
import { For, Match, Show, Switch } from 'solid-js';
import { planName } from './labels';
import {
  formatUnknown,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import type { AccountRow } from './People';
import { OwnerTime } from './present';

type AccountApiPolicy = {
  account_id?: string;
  access_version?: number | null;
  evaluated_at?: string;
  rights?: {
    user_id: string;
    model: string;
    access: 'deny' | 'free' | 'included' | 'paid';
    reason?: string | null;
    limits: {
      scope?: string;
      period: string;
      metric: string;
      value: number | string;
      window_known?: boolean;
      partial_calendar?: boolean;
    }[];
  }[];
};

const ENTITLEMENT_SOURCES = new Map([
  ['manual', 'Ручное назначение'],
  ['team', 'Подписка команды'],
  ['personal', 'Личная подписка'],
  ['account', 'Базовый тариф аккаунта'],
]);
const API_ACCESS_LABELS = {
  deny: 'Запрещено',
  free: 'Бесплатно',
  included: 'Включено',
  paid: 'Платно',
};
const API_ACCESS_REASONS = new Map([
  ['account_inactive', 'Аккаунт неактивен'],
  ['entitlement_expired', 'Право доступа истекло'],
  ['policy_denied', 'Запрещено правилом'],
  ['price_unknown', 'Цена не подтверждена'],
  ['quota_exceeded', 'Нулевой лимит запросов'],
  ['route_forbidden', 'Нет разрешённого маршрута'],
  ['conflict', 'Конфликт правил'],
]);
const LIMIT_SCOPES = new Map([
  ['account', 'аккаунт'],
  ['channel', 'канал'],
  ['profile', 'профиль'],
  ['team', 'команда'],
  ['workspace', 'рабочая область'],
  ['model', 'модель'],
]);
const USD = new Intl.NumberFormat('ru-RU', {
  style: 'currency',
  currency: 'USD',
  maximumFractionDigits: 6,
});
const LIMIT_PERIODS = new Map([
  ['concurrent', 'одновременно'],
  ['minute', 'минута'],
  ['5h', '5 часов'],
  ['day', 'сутки'],
  ['week', 'неделя'],
  ['month', 'месяц'],
]);

function apiLimitLabel(
  limit: NonNullable<AccountApiPolicy['rights']>[number]['limits'][number]
) {
  const { value, metric, period, scope } = limit;
  const amount =
    value === 'unlimited'
      ? 'Без ограничения'
      : value === 'deny'
        ? 'Запрещено'
        : value === 'inherit'
          ? 'Наследуется'
          : typeof value !== 'number'
            ? 'Не определено'
            : metric === 'budgetMicroUsd'
              ? USD.format(value / 1_000_000)
              : `${value} ${metric === 'tokens' ? 'токенов' : metric === 'requests' ? 'запросов' : metric}`;
  const windowNote =
    limit.window_known === false
      ? 'окно не подтверждено'
      : limit.partial_calendar
        ? 'неполное календарное окно'
        : null;
  return [
    amount,
    LIMIT_PERIODS.get(period) ?? period,
    scope ? (LIMIT_SCOPES.get(scope) ?? scope) : null,
    windowNote,
  ]
    .filter(Boolean)
    .join(' · ');
}

export function AccountModels(props: { account: AccountRow }) {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery<AccountApiPolicy>(
    () => `policy:account:${props.account.account_id}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'policy', {
          account_id: props.account.account_id,
        })
        .then((value) => value as AccountApiPolicy)
  );
  const policy = () => {
    const value = result.data();
    return value?.account_id === props.account.account_id &&
      typeof value.access_version === 'number' &&
      Array.isArray(value.rights)
      ? value
      : undefined;
  };
  const entitlement = () => props.account.entitlement;
  const models = () => {
    const subscribed = entitlement()?.subscribed;
    return typeof subscribed === 'boolean' ? modelsForPlan(subscribed) : null;
  };
  const plans = useAiBillingPlansQuery();
  const tariff = () =>
    plans.data?.plans.find((plan) => plan.tier === entitlement()?.plan_tier);

  return (
    <section aria-label="Модели и лимиты">
      <h4>Модели и лимиты</h4>
      <dl class="owner-kv">
        <div>
          <dt>Действующий тариф</dt>
          <dd>
            <Show when={entitlement()?.plan_tier} fallback={<OwnerUnknown />}>
              {(tier) => planName(tier())}
            </Show>
          </dd>
        </div>
        <div>
          <dt>Источник тарифа</dt>
          <dd>
            {ENTITLEMENT_SOURCES.get(entitlement()?.source ?? '') ??
              formatUnknown(entitlement()?.source)}
          </dd>
        </div>
        <Show when={entitlement()?.expires_at}>
          {(expires) => (
            <div>
              <dt>Действует до</dt>
              <dd>
                <OwnerTime value={expires()} />
              </dd>
            </div>
          )}
        </Show>
        <div>
          <dt>Включено по каталогу тарифа</dt>
          <dd>
            <Show
              when={tariff()}
              fallback={
                <OwnerUnknown note="Для этого тарифа нет данных каталога" />
              }
            >
              {(plan) =>
                `${USD.format(plan().included_ai_cents_per_seat / 100)} · ${plan().tier === 'free' ? 'за календарный месяц' : 'на место за расчётный период'}`
              }
            </Show>
          </dd>
        </div>
      </dl>
      <section aria-label="Модели чата">
        <h4>Модели чата</h4>
        <p class="owner-note">
          Встроенный каталог по тарифу. Не подтверждает доступность модели прямо
          сейчас.
        </p>
        <Show
          when={models()}
          fallback={<OwnerUnknown note="Тариф не подтверждён" />}
        >
          {(ids) => (
            <ul>
              <For each={ids()}>
                {(id) => <li title={id}>{MODEL_PRETTYNAME[id]}</li>}
              </For>
            </ul>
          )}
        </Show>
      </section>
      <section aria-label="Политика API">
        <h4>Политика API</h4>
        <p class="owner-note">
          Опубликованные правила для профилей аккаунта. Ограничения конкретного
          ключа, доступность поставщиков и текущий остаток здесь не учтены.
        </p>
        <Switch>
          <Match when={result.loading()}>
            <OwnerLoading label="Загружаю правила API…" />
          </Match>
          <Match when={result.error()}>
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          </Match>
          <Match when={policy()}>
            {(data) => (
              <>
                <p class="owner-note">
                  Версия {data().access_version} ·{' '}
                  <OwnerTime value={data().evaluated_at} />
                </p>
                <Show
                  when={data().rights!.length > 0}
                  fallback={
                    <OwnerEmpty label="В опубликованной политике нет моделей API" />
                  }
                >
                  <div class="owner-table-scroll">
                    <table class="owner-table">
                      <thead>
                        <tr>
                          <th>Модель</th>
                          <th>Профиль</th>
                          <th>Доступ</th>
                          <th>Лимиты по правилу</th>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={data().rights}>
                          {(right) => (
                            <tr>
                              <td>
                                <code>{right.model}</code>
                              </td>
                              <td>
                                <code>{right.user_id}</code>
                              </td>
                              <td>
                                {right.access === 'deny' && right.reason
                                  ? (API_ACCESS_REASONS.get(right.reason) ?? (
                                      <OwnerUnknown />
                                    ))
                                  : (API_ACCESS_LABELS[right.access] ?? (
                                      <OwnerUnknown />
                                    ))}
                              </td>
                              <td>
                                <Show
                                  when={right.limits.length > 0}
                                  fallback="Не заданы"
                                >
                                  <ul>
                                    <For each={right.limits}>
                                      {(limit) => (
                                        <li>{apiLimitLabel(limit)}</li>
                                      )}
                                    </For>
                                  </ul>
                                </Show>
                              </td>
                            </tr>
                          )}
                        </For>
                      </tbody>
                    </table>
                  </div>
                </Show>
              </>
            )}
          </Match>
          <Match when={true}>
            <OwnerUnknown
              label="Недоступно"
              note="Сервер не подтвердил правила API для этой учётной записи"
            />
          </Match>
        </Switch>
      </section>
    </section>
  );
}

// Same projection and units as the account's own `/account/quotas` view.
type AccountLiveQuotaPool = {
  familyLabel?: string;
  unit?: string;
  windowKind?: string;
  limitAmount?: number | null;
  remainingAmount?: number | null;
  resetAt?: string | null;
  fallbackActive?: boolean;
};

// One routed request as Core reports it: time, route and outcome only.
type AccountRequestTrace = {
  at?: string;
  modelRequested?: string | null;
  modelServed?: string | null;
  servedPoolId?: string | null;
  fallbackReason?: string | null;
  state?: string;
};

type AccountLiveQuotasRead = {
  quota_state?: string;
  quotas?: { aiPaused?: boolean; pools?: AccountLiveQuotaPool[] } | null;
  request_trace_state?: string;
  request_traces?: AccountRequestTrace[] | null;
};

const REQUEST_TRACE_LIMIT = 20;
const FALLBACK_REASON_LABELS: Record<string, string | undefined> =
  Object.assign(Object.create(null), {
    user_window_exhausted: 'Личный лимит исчерпан',
    pool_exhausted: 'Ёмкость пула исчерпана',
    upstream_cooldown: 'Источник на паузе после 429',
    unrecorded: 'Причина не зафиксирована',
  });
const REQUEST_STATE_LABELS: Record<string, string | undefined> = Object.assign(
  Object.create(null),
  {
    reserved: 'Резерв создан',
    pending_reconciliation: 'Ожидает сверки',
    settled: 'Завершён',
    released: 'Резерв снят',
    expired: 'Резерв истёк',
  }
);

/** Live remaining model quotas of the selected account, straight from Core. */
export function AccountLiveQuotas(props: { accountId: string }) {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery<AccountLiveQuotasRead>(
    () => `account-quotas:${props.accountId}`,
    async (ctx) => {
      const page = await owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'allocations', {
          view: 'account_quotas',
          account_id: props.accountId,
        });
      return page as AccountLiveQuotasRead;
    }
  );
  // Only a live Core snapshot carries amounts; anything else is "unavailable".
  const live = () => {
    const read = result.data();
    return read?.quota_state === 'live' && read.quotas ? read.quotas : null;
  };
  // The trace is a separate Core read: it can be live while quotas are not, and
  // the reverse. Absent (an older server) is unavailable, never "no requests".
  const traces = () => {
    const read = result.data();
    return read?.request_trace_state === 'live' &&
      Array.isArray(read.request_traces)
      ? read.request_traces.slice(0, REQUEST_TRACE_LIMIT)
      : null;
  };
  return (
    <>
      <section aria-label="Остатки лимитов моделей">
        <h4>Остатки лимитов моделей</h4>
        <Switch>
          <Match when={result.loading()}>
            <OwnerLoading label="Загружаю остатки лимитов…" />
          </Match>
          <Match when={result.error()}>
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          </Match>
          <Match when={live()}>
            {(quotas) => (
              <>
                <Show when={quotas().aiPaused}>
                  <div class="owner-note">Доступ к моделям приостановлен</div>
                </Show>
                <Show
                  when={(quotas().pools ?? []).length > 0}
                  fallback={<OwnerEmpty label="Лимиты не назначены" />}
                >
                  <div class="owner-table-scroll">
                    <table class="owner-table">
                      <thead>
                        <tr>
                          <th>Семейство</th>
                          <th>Осталось</th>
                          <th>Лимит</th>
                          <th>Период</th>
                          <th>Сброс</th>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={quotas().pools ?? []}>
                          {(pool) => (
                            <tr>
                              <td>
                                {pool.familyLabel ?? <OwnerUnknown />}
                                <Show when={pool.fallbackActive}>
                                  {' '}
                                  <span class="owner-note">резерв активен</span>
                                </Show>
                              </td>
                              <td>
                                {formatUnknown(pool.remainingAmount)}{' '}
                                {pool.unit ?? ''}
                              </td>
                              <td>
                                {formatUnknown(pool.limitAmount)}{' '}
                                {pool.unit ?? ''}
                              </td>
                              <td>{formatUnknown(pool.windowKind)}</td>
                              <td>
                                <OwnerTime
                                  value={pool.resetAt}
                                  empty={<OwnerUnknown label="не указан" />}
                                />
                              </td>
                            </tr>
                          )}
                        </For>
                      </tbody>
                    </table>
                  </div>
                </Show>
              </>
            )}
          </Match>
          <Match when={true}>
            <div class="owner-status" role="status">
              <OwnerUnknown
                label="Недоступно"
                note="Сервис лимитов не ответил, остаток неизвестен"
              />{' '}
              <Button
                type="button"
                size="sm"
                variant="secondary"
                onClick={result.refetch}
              >
                Повторить
              </Button>
            </div>
          </Match>
        </Switch>
      </section>
      <Show when={!result.loading() && !result.error()}>
        <section aria-label="Последние запросы к моделям">
          <h4>Последние запросы к моделям</h4>
          <Show
            when={traces()}
            fallback={
              <div class="owner-status" role="status">
                <OwnerUnknown
                  label={
                    result.data()?.request_trace_state === 'not_configured'
                      ? 'Не настроено'
                      : 'Недоступно'
                  }
                  note="Журнал маршрутизации не ответил, были ли запросы, неизвестно"
                />{' '}
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  onClick={result.refetch}
                >
                  Повторить
                </Button>
              </div>
            }
          >
            {(rows) => (
              <Show
                when={rows().length > 0}
                fallback={<OwnerEmpty label="Запросов ещё не было" />}
              >
                <div class="owner-table-scroll">
                  <table class="owner-table">
                    <thead>
                      <tr>
                        <th>Время</th>
                        <th>Запрошена</th>
                        <th>Отдана</th>
                        <th>Пул</th>
                        <th>Причина резерва</th>
                        <th>Состояние</th>
                      </tr>
                    </thead>
                    <tbody>
                      <For each={rows()}>
                        {(trace) => (
                          <tr>
                            <td>
                              <OwnerTime value={trace.at} />
                            </td>
                            <td>{formatUnknown(trace.modelRequested)}</td>
                            <td>{formatUnknown(trace.modelServed)}</td>
                            <td>{formatUnknown(trace.servedPoolId)}</td>
                            <td>
                              {trace.fallbackReason
                                ? (FALLBACK_REASON_LABELS[
                                    trace.fallbackReason
                                  ] ?? 'Причина неизвестна')
                                : '—'}
                            </td>
                            <td>
                              {REQUEST_STATE_LABELS[trace.state ?? ''] ??
                                'Состояние неизвестно'}
                            </td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </div>
              </Show>
            )}
          </Show>
        </section>
      </Show>
    </>
  );
}
