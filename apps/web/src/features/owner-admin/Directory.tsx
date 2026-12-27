import {
  MODEL_PRETTYNAME,
  modelsForPlan,
} from '@core/component/AI/constant/model';
import { useAiBillingPlansQuery } from '@queries/auth/ai-billing';
import { Button } from '@ui/components/Button';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  Match,
  Show,
  Switch,
} from 'solid-js';
import type { OwnerReason } from './client';
import {
  type CommandDraft,
  CommandRunner,
  formatUnknown,
  ObjectSplit,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

type DirectoryTab = 'people' | 'companies' | 'invitations' | 'teams';

// Wire rows are projected JSON; every field is optional at the boundary so a
// missing source never renders as zero/inactive.
type AccountRow = {
  account_id: string;
  status?: string;
  created_at?: string;
  activated_at?: string;
  handle?: string | null;
  display_name?: string | null;
  entitlement?: {
    plan_tier?: string;
    subscribed?: boolean;
    source?: string;
    expires_at?: string | null;
  } | null;
  company_status?: string;
  teams?: string[];
  passkeys?: number;
  application_keys?: Array<{ id: string; label: string }>;
  key_operations?: Array<{ operation_id: string; state: string; kind: string }>;
  profiles?: Array<{
    rox_user_id?: string;
    primary?: boolean;
    name?: string | null;
    email_hint?: string | null;
    company_id?: number | null;
    company_name?: string | null;
  }>;
  assignments?: Array<{
    assignment_id: string;
    plan_tier?: string;
    starts_at?: string;
    ends_at?: string;
    revoked_at?: string | null;
  }>;
};

type CompanyRow = {
  company_id: number;
  name?: string;
  status?: string;
  members?: number;
};

type InvitationRow = {
  invitation_id: string;
  display_name?: string;
  recipient?: string;
  team_id?: string | null;
  plan_tier?: string;
  account_id?: string | null;
  created_at?: string;
  ends_at?: string;
  sent_at?: string | null;
  resolved_at?: string | null;
  delivery_state?: string;
  signup_verified?: boolean;
  state?: string;
};

type TeamRow = {
  team_id: string;
  name?: string;
  archived?: boolean;
  owner_account_id?: string | null;
  owner_conflict?: boolean;
  membership_conflict?: boolean;
  member_count?: number;
};

type TeamWorkspace = {
  team_id: string;
  name?: string;
  version?: number;
  owner_account_id?: string | null;
  archived?: boolean;
  owner_conflict?: boolean;
  membership_conflict?: boolean;
  members?: Array<{
    account_id?: string | null;
    subject?: string;
    role?: string;
    agent?: boolean;
    crm_access?: boolean;
    active?: boolean;
    membership_conflict?: boolean;
  }>;
  invites?: Array<{
    invite_id: string;
    role?: string;
    created_at?: string;
    delivery?: string;
  }>;
  applications?: Array<{
    application_id: string;
    account_id?: string;
    created_at?: string;
  }>;
  channels?: Array<{
    channel_id: string;
    name?: string;
    auto_join_team?: boolean;
    published?: boolean;
  }>;
  published_channels?: Array<{
    channel_id: string;
    title?: string;
    subscription_policy?: string;
  }>;
  agents?: Array<{
    agent_id?: string;
    creator_account_id?: string | null;
    activity?: string;
    member?: boolean;
  }>;
  orphaned_jobs?: Array<{
    agent_id?: string;
    job_id?: string;
    status?: string;
  }>;
  history?: Array<{
    account_id?: string;
    role?: string;
    version?: number;
    valid_from?: string;
    valid_until?: string | null;
    ended_version?: number | null;
  }>;
};

const REASONS: OwnerReason[] = [
  'account_management',
  'entitlement_change',
  'access_review',
  'security_review',
  'incident_response',
  'privacy_request',
  'policy_change',
];

function ReasonSelect(props: {
  value: OwnerReason;
  onChange: (next: OwnerReason) => void;
}) {
  return (
    <label class="owner-form">
      Основание
      <select
        aria-label="Основание команды"
        value={props.value}
        onChange={(event) =>
          props.onChange(event.currentTarget.value as OwnerReason)
        }
      >
        <For each={REASONS}>
          {(reason) => <option value={reason}>{reason}</option>}
        </For>
      </select>
    </label>
  );
}

export function Directory(props: {
  search: string;
  initialTab?: DirectoryTab;
  spaces?: boolean;
}) {
  const [tab, setTab] = createSignal<DirectoryTab>(
    props.initialTab ?? (props.spaces ? 'teams' : 'people')
  );
  // The shell reuses this component across sibling sections: follow the
  // section instead of sticking to the first tab.
  createEffect(() => {
    setTab(props.initialTab ?? (props.spaces ? 'teams' : 'people'));
  });
  return (
    <section aria-label="Справочник" class="owner-section">
      <h2>{props.spaces ? 'Пространства' : 'Справочник'}</h2>
      <div
        role="tablist"
        aria-label="Виды справочника"
        class="owner-row-actions"
      >
        <For
          each={
            [
              ['people', 'Люди'],
              ['companies', 'Компании'],
              ['invitations', 'Приглашения'],
              ['teams', 'Команды'],
            ] as Array<[DirectoryTab, string]>
          }
        >
          {([name, label]) => (
            <button
              type="button"
              role="tab"
              aria-selected={tab() === name}
              class={`owner-btn ${tab() === name ? 'owner-btn-primary' : ''}`}
              onClick={() => setTab(name)}
            >
              {label}
            </button>
          )}
        </For>
      </div>
      <Switch>
        <Match when={tab() === 'people'}>
          <PeopleList search={props.search} />
        </Match>
        <Match when={tab() === 'companies'}>
          <CompaniesList search={props.search} />
        </Match>
        <Match when={tab() === 'invitations'}>
          <InvitationsList search={props.search} />
        </Match>
        <Match when={tab() === 'teams'}>
          <TeamsList search={props.search} spaces={props.spaces} />
        </Match>
      </Switch>
    </section>
  );
}

function useDirectoryRead<T>(query: () => Record<string, unknown>) {
  const owner = useOwnerAdmin();
  return useOwnerQuery<{ items: T[]; next_offset: number | null }>(
    () => `directory:${JSON.stringify(query())}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'directory', query())
        .then((page) => page as { items: T[]; next_offset: number | null })
  );
}

function PeopleList(props: { search: string }) {
  const query = createMemo(() => ({
    view: 'accounts',
    ...(props.search.trim() ? { search: props.search.trim() } : {}),
    limit: 25,
  }));
  const result = useDirectoryRead<AccountRow>(query);
  const [selected, setSelected] = createSignal<string | undefined>(undefined);

  return (
    <Show
      when={!result.loading()}
      fallback={<OwnerLoading label="Загружаю людей…" />}
    >
      <Show
        when={!result.error()}
        fallback={
          <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
        }
      >
        <ObjectSplit
          items={result.data()?.items ?? []}
          getKey={(item) => item.account_id}
          listLabel="Люди"
          emptyLabel="Пусто: люди не найдены"
          selectedKey={selected()}
          onSelect={setSelected}
          renderRow={(item) => (
            <div>
              <div>{item.display_name ?? item.handle ?? <OwnerUnknown />}</div>
              <div class="owner-note">
                <code>{item.account_id}</code> ·{' '}
                {item.status ?? 'статус неизвестен'}
              </div>
            </div>
          )}
          renderCard={(item) => (
            <PersonCard account={item} onChanged={result.refetch} />
          )}
        />
      </Show>
    </Show>
  );
}

function PersonCard(props: { account: AccountRow; onChanged: () => void }) {
  const owner = useOwnerAdmin();
  const account = props.account;
  return (
    <div>
      <h3>
        {account.display_name ?? account.handle ?? 'Без имени'}{' '}
        <span class="owner-note">
          <code>{account.account_id}</code>
        </span>
      </h3>
      <dl class="owner-kv">
        <div>
          <dt>Статус</dt>
          <dd>
            {account.status ?? (
              <OwnerUnknown note="Статус не возвращён источником" />
            )}
          </dd>
        </div>
        <div>
          <dt>Создан</dt>
          <dd>{formatUnknown(account.created_at)}</dd>
        </div>
        <div>
          <dt>Компания</dt>
          <dd>{account.company_status ?? <OwnerUnknown />}</dd>
        </div>
        <div>
          <dt>Ключи доступа</dt>
          <dd>
            {account.passkeys ?? (
              <OwnerUnknown note="Число ключей неизвестно" />
            )}
          </dd>
        </div>
        <div>
          <dt>Команды</dt>
          <dd>
            {account.teams && account.teams.length > 0 ? (
              account.teams.join(', ')
            ) : (
              <OwnerUnknown note="Состав команд неизвестен" />
            )}
          </dd>
        </div>
      </dl>
      <div class="owner-row-actions">
        <Button
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => owner.openAllocations('account', account.account_id)}
        >
          Открыть лимиты аккаунта
        </Button>
      </div>
      <Show when={account.status === 'closed' && account.activated_at}>
        <RestoreAccount
          accountId={account.account_id}
          onChanged={props.onChanged}
        />
      </Show>
      <AccountModels account={account} />
      <AccountLiveQuotas accountId={account.account_id} />
      <h4>Назначения тарифа</h4>
      <Show
        when={(account.assignments ?? []).length > 0}
        fallback={<OwnerEmpty label="Пусто: назначений нет" />}
      >
        <table class="owner-table">
          <thead>
            <tr>
              <th>Тариф</th>
              <th>Начало</th>
              <th>Конец</th>
              <th>Отзыв</th>
              <th />
            </tr>
          </thead>
          <tbody>
            <For each={account.assignments ?? []}>
              {(assignment) => (
                <tr>
                  <td>{assignment.plan_tier ?? <OwnerUnknown />}</td>
                  <td>{formatUnknown(assignment.starts_at)}</td>
                  <td>{formatUnknown(assignment.ends_at)}</td>
                  <td>
                    {assignment.revoked_at ?? (
                      <span class="owner-note">действует</span>
                    )}
                  </td>
                  <td>
                    <Show when={!assignment.revoked_at}>
                      <RevokeAssignment
                        accountId={account.account_id}
                        assignmentId={assignment.assignment_id}
                        onChanged={props.onChanged}
                      />
                    </Show>
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </Show>
      <AssignPlan accountId={account.account_id} onChanged={props.onChanged} />
    </div>
  );
}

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

const PLAN_LABELS = new Map([
  ['free', 'Free'],
  ['rox_pilot', 'Rox Pilot'],
  ['premium', 'Pro'],
  ['business', 'Business'],
  ['max', 'Max'],
]);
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

function AccountModels(props: { account: AccountRow }) {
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
            {PLAN_LABELS.get(entitlement()?.plan_tier ?? '') ?? (
              <OwnerUnknown />
            )}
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
              <dd>{expires()}</dd>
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
                  {formatUnknown(data().evaluated_at)}
                </p>
                <Show
                  when={data().rights!.length > 0}
                  fallback={
                    <OwnerEmpty label="В опубликованной политике нет моделей API" />
                  }
                >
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
                                    {(limit) => <li>{apiLimitLabel(limit)}</li>}
                                  </For>
                                </ul>
                              </Show>
                            </td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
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
function AccountLiveQuotas(props: { accountId: string }) {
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
                  fallback={<OwnerEmpty label="Пусто: лимиты не назначены" />}
                >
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
                            <td>{formatUnknown(pool.resetAt)}</td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </Show>
              </>
            )}
          </Match>
          <Match when={true}>
            <div class="owner-status" role="status">
              <OwnerUnknown
                label="Недоступно"
                note="Сервис лимитов не ответил — это не ноль"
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
                  note="Журнал маршрутизации не ответил — это не «запросов не было»"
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
                fallback={<OwnerEmpty label="Пусто: запросов ещё не было" />}
              >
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
                          <td>{formatUnknown(trace.at)}</td>
                          <td>{formatUnknown(trace.modelRequested)}</td>
                          <td>{formatUnknown(trace.modelServed)}</td>
                          <td>{formatUnknown(trace.servedPoolId)}</td>
                          <td>
                            {trace.fallbackReason
                              ? (FALLBACK_REASON_LABELS[trace.fallbackReason] ??
                                'Причина неизвестна')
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
              </Show>
            )}
          </Show>
        </section>
      </Show>
    </>
  );
}

function AssignPlan(props: { accountId: string; onChanged: () => void }) {
  const [tier, setTier] = createSignal('rox_pilot');
  const [starts, setStarts] = createSignal('');
  const [ends, setEnds] = createSignal('');
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Назначить тариф',
    supported: starts().length > 0 && ends().length > 0,
    unsupportedReason:
      starts().length > 0 && ends().length > 0
        ? undefined
        : 'Укажите начало и конец действия тарифа',
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'directory',
        input: {
          action: 'assign',
          account_id: props.accountId,
          plan_tier: tier(),
          starts_at: starts(),
          ends_at: ends(),
        },
      },
    },
  }));
  return (
    <div>
      <h4>Новое назначение</h4>
      <div class="owner-form">
        <label>
          Тариф
          <input
            aria-label="Тариф"
            value={tier()}
            onInput={(e) => setTier(e.currentTarget.value)}
          />
        </label>
        <label>
          Начало (ISO)
          <input
            aria-label="Начало"
            value={starts()}
            onInput={(e) => setStarts(e.currentTarget.value)}
          />
        </label>
        <label>
          Конец (ISO)
          <input
            aria-label="Конец"
            value={ends()}
            onInput={(e) => setEnds(e.currentTarget.value)}
          />
        </label>
        <ReasonSelect value={reason()} onChange={setReason} />
      </div>
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </div>
  );
}

function RestoreAccount(props: { accountId: string; onChanged: () => void }) {
  const [reason, setReason] = createSignal<OwnerReason>('account_management');
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Восстановить',
    supported: true,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'directory',
        input: { action: 'restore_account', account_id: props.accountId },
      },
    },
  }));
  return (
    <details>
      <summary>Восстановить аккаунт</summary>
      <p class="owner-note">
        Можно в течение 30 дней после закрытия. Сначала убедитесь, что просит
        сам владелец аккаунта. Регулярные задачи, сессии агентов и ключи API не
        вернутся. Если срок прошёл или вход владельца удалён, проверка ответит,
        что версия объекта изменилась: такой аккаунт не восстановить.
      </p>
      <ReasonSelect value={reason()} onChange={setReason} />
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </details>
  );
}

function RevokeAssignment(props: {
  accountId: string;
  assignmentId: string;
  onChanged: () => void;
}) {
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Отозвать',
    supported: true,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'directory',
        input: {
          action: 'revoke',
          account_id: props.accountId,
          assignment_id: props.assignmentId,
        },
      },
    },
  }));
  return (
    <details>
      <summary>Отозвать назначение</summary>
      <ReasonSelect value={reason()} onChange={setReason} />
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </details>
  );
}

function CompaniesList(props: { search: string }) {
  const query = createMemo(() => ({
    view: 'companies',
    ...(props.search.trim() ? { search: props.search.trim() } : {}),
    limit: 25,
  }));
  const result = useDirectoryRead<CompanyRow>(query);
  const [selected, setSelected] = createSignal<string | undefined>(undefined);
  return (
    <Show
      when={!result.loading()}
      fallback={<OwnerLoading label="Загружаю компании…" />}
    >
      <Show
        when={!result.error()}
        fallback={
          <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
        }
      >
        <ObjectSplit
          items={result.data()?.items ?? []}
          getKey={(item) => String(item.company_id)}
          listLabel="Компании"
          emptyLabel="Пусто: компании не найдены"
          selectedKey={selected()}
          onSelect={setSelected}
          renderRow={(item) => (
            <div>
              <div>{item.name ?? <OwnerUnknown />}</div>
              <div class="owner-note">
                id {item.company_id} · {item.status ?? 'статус неизвестен'} ·{' '}
                {item.members ?? (
                  <OwnerUnknown note="Число участников неизвестно" />
                )}{' '}
                уч.
              </div>
            </div>
          )}
          renderCard={(item) => (
            <dl class="owner-kv">
              <div>
                <dt>Название</dt>
                <dd>{item.name ?? <OwnerUnknown />}</dd>
              </div>
              <div>
                <dt>Статус</dt>
                <dd>{item.status ?? <OwnerUnknown />}</dd>
              </div>
              <div>
                <dt>Участники</dt>
                <dd>
                  {item.members ?? (
                    <OwnerUnknown note="Источник не вернул число" />
                  )}
                </dd>
              </div>
            </dl>
          )}
        />
      </Show>
    </Show>
  );
}

function InvitationsList(props: { search: string }) {
  const query = createMemo(() => ({
    view: 'invitations',
    ...(props.search.trim() ? { search: props.search.trim() } : {}),
    limit: 25,
  }));
  const result = useDirectoryRead<InvitationRow>(query);
  const [selected, setSelected] = createSignal<string | undefined>(undefined);
  return (
    <Show
      when={!result.loading()}
      fallback={<OwnerLoading label="Загружаю приглашения…" />}
    >
      <Show
        when={!result.error()}
        fallback={
          <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
        }
      >
        <ObjectSplit
          items={result.data()?.items ?? []}
          getKey={(item) => item.invitation_id}
          listLabel="Приглашения"
          emptyLabel="Пусто: приглашений нет"
          selectedKey={selected()}
          onSelect={setSelected}
          renderRow={(item) => (
            <div>
              <div>
                {item.display_name ?? item.recipient ?? <OwnerUnknown />}
              </div>
              <div class="owner-note">
                {item.state ?? 'состояние неизвестно'} · {item.plan_tier ?? '—'}
              </div>
            </div>
          )}
          renderCard={(item) => (
            <InvitationCard invitation={item} onChanged={result.refetch} />
          )}
        />
      </Show>
    </Show>
  );
}

function InvitationCard(props: {
  invitation: InvitationRow;
  onChanged: () => void;
}) {
  const invitation = props.invitation;
  const [reason, setReason] = createSignal<OwnerReason>('account_management');
  const expired = () => invitation.state === 'expired';
  const resendDraft = createMemo<CommandDraft>(() => ({
    label: 'Отправить повторно',
    supported: !expired(),
    unsupportedReason: expired()
      ? 'Приглашение просрочено: повторная отправка недоступна'
      : undefined,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'directory',
        input: { action: 'resend', invitation_id: invitation.invitation_id },
      },
    },
  }));
  const cancelDraft = createMemo<CommandDraft>(() => ({
    label: 'Отменить приглашение',
    supported: true,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'directory',
        input: { action: 'cancel', invitation_id: invitation.invitation_id },
      },
    },
  }));
  return (
    <div>
      <h3>
        {invitation.display_name ?? 'Без имени'}{' '}
        <span class="owner-note">
          <code>{invitation.invitation_id}</code>
        </span>
      </h3>
      <dl class="owner-kv">
        <div>
          <dt>Получатель</dt>
          <dd>{invitation.recipient ?? <OwnerUnknown />}</dd>
        </div>
        <div>
          <dt>Состояние</dt>
          <dd>{invitation.state ?? <OwnerUnknown />}</dd>
        </div>
        <div>
          <dt>Доставка</dt>
          <dd>
            {invitation.delivery_state ?? (
              <OwnerUnknown note="Состояние доставки неизвестно" />
            )}
          </dd>
        </div>
        <div>
          <dt>Регистрация подтверждена</dt>
          <dd>
            {invitation.signup_verified === undefined ? (
              <OwnerUnknown />
            ) : invitation.signup_verified ? (
              'да'
            ) : (
              'нет'
            )}
          </dd>
        </div>
      </dl>
      <ReasonSelect value={reason()} onChange={setReason} />
      <CommandRunner draft={resendDraft} onApplied={props.onChanged} compact />
      <CommandRunner draft={cancelDraft} onApplied={props.onChanged} compact />
    </div>
  );
}

function TeamsList(props: { search: string; spaces?: boolean }) {
  const owner = useOwnerAdmin();
  const listQuery = useOwnerQuery<{
    teams: TeamRow[];
    next_offset: number | null;
  }>(
    () => `membership:teams:${props.search.trim()}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'membership', { limit: 25 })
        .then(
          (page) => page as { teams: TeamRow[]; next_offset: number | null }
        )
  );
  const [selected, setSelected] = createSignal<string | undefined>(undefined);
  const teams = createMemo(() => {
    const needle = props.search.trim().toLowerCase();
    const all = listQuery.data()?.teams ?? [];
    if (!needle) return all;
    return all.filter(
      (team) =>
        team.team_id.toLowerCase() === needle ||
        (team.name ?? '').toLowerCase().includes(needle)
    );
  });
  return (
    <Show
      when={!listQuery.loading()}
      fallback={<OwnerLoading label="Загружаю команды…" />}
    >
      <Show
        when={!listQuery.error()}
        fallback={
          <OwnerErrorView
            error={listQuery.error()!}
            onRetry={listQuery.refetch}
          />
        }
      >
        <ObjectSplit
          items={teams()}
          getKey={(item) => item.team_id}
          listLabel="Команды"
          emptyLabel="Пусто: команды не найдены"
          selectedKey={selected()}
          onSelect={setSelected}
          renderRow={(item) => (
            <div>
              <div>{item.name ?? <OwnerUnknown />}</div>
              <div class="owner-note">
                <code>{item.team_id}</code> ·{' '}
                {item.archived ? 'архив' : 'активна'}
                {item.owner_conflict || item.membership_conflict
                  ? ' · конфликт'
                  : ''}
              </div>
            </div>
          )}
          renderCard={(item) => (
            <TeamCard
              teamId={item.team_id}
              spaces={props.spaces}
              onChanged={listQuery.refetch}
            />
          )}
        />
      </Show>
    </Show>
  );
}

function TeamCard(props: {
  teamId: string;
  spaces?: boolean;
  onChanged: () => void;
}) {
  const owner = useOwnerAdmin();
  const detail = useOwnerQuery<TeamWorkspace>(
    () => `membership:workspace:${props.teamId}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'membership', {
          team_id: props.teamId,
          limit: 25,
        })
        .then((page) => page as TeamWorkspace)
  );
  const [reason, setReason] = createSignal<OwnerReason>('access_review');
  const [memberAccount, setMemberAccount] = createSignal('');
  const [memberRole, setMemberRole] = createSignal<'member' | 'admin'>(
    'member'
  );
  const addMemberDraft = createMemo<CommandDraft>(() => ({
    label: 'Добавить участника',
    supported: memberAccount().trim().length > 0,
    unsupportedReason: 'Укажите идентификатор учётной записи',
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'membership',
        input: {
          action: 'add_member',
          team_id: props.teamId,
          account_id: memberAccount().trim(),
          role: memberRole(),
        },
      },
    },
  }));
  return (
    <Show
      when={!detail.loading()}
      fallback={<OwnerLoading label="Загружаю команду…" />}
    >
      <Show
        when={!detail.error()}
        fallback={
          <OwnerErrorView error={detail.error()!} onRetry={detail.refetch} />
        }
      >
        <Show when={detail.data()}>
          {(team) => (
            <div>
              <h3>
                {team().name ?? 'Без названия'}{' '}
                <span class="owner-note">
                  <code>{team().team_id}</code>
                </span>
              </h3>
              <Show when={team().owner_conflict || team().membership_conflict}>
                <div role="alert" class="owner-status owner-status-error">
                  Конфликт состава: владелец или членство не подтверждены
                  источником.
                </div>
              </Show>
              <Show when={!props.spaces}>
                <h4>Участники</h4>
                <Show
                  when={(team().members ?? []).length > 0}
                  fallback={<OwnerEmpty label="Пусто: участников нет" />}
                >
                  <table class="owner-table">
                    <thead>
                      <tr>
                        <th>Учётная запись</th>
                        <th>Роль</th>
                        <th>Активна</th>
                      </tr>
                    </thead>
                    <tbody>
                      <For each={team().members ?? []}>
                        {(member) => (
                          <tr>
                            <td>
                              <code>
                                {member.account_id ?? member.subject ?? '—'}
                              </code>
                              {member.membership_conflict ? ' · конфликт' : ''}
                            </td>
                            <td>{member.role ?? <OwnerUnknown />}</td>
                            <td>
                              {member.active === undefined ? (
                                <OwnerUnknown />
                              ) : member.active ? (
                                'да'
                              ) : (
                                'нет'
                              )}
                            </td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </Show>
                <h4>Заявки</h4>
                <Show
                  when={(team().applications ?? []).length > 0}
                  fallback={<OwnerEmpty label="Пусто: заявок нет" />}
                >
                  <For each={team().applications ?? []}>
                    {(application) => (
                      <ApplicationReview
                        teamId={props.teamId}
                        applicationId={application.application_id}
                        accountId={application.account_id}
                        onChanged={() => {
                          detail.refetch();
                          props.onChanged();
                        }}
                      />
                    )}
                  </For>
                </Show>
                <h4>Добавить участника</h4>
                <div class="owner-form">
                  <label>
                    Идентификатор учётной записи
                    <input
                      aria-label="Идентификатор учётной записи"
                      value={memberAccount()}
                      onInput={(e) => setMemberAccount(e.currentTarget.value)}
                    />
                  </label>
                  <label>
                    Роль
                    <select
                      aria-label="Роль"
                      value={memberRole()}
                      onChange={(e) =>
                        setMemberRole(
                          e.currentTarget.value as 'member' | 'admin'
                        )
                      }
                    >
                      <option value="member">member</option>
                      <option value="admin">admin</option>
                    </select>
                  </label>
                  <ReasonSelect value={reason()} onChange={setReason} />
                </div>
                <CommandRunner
                  draft={addMemberDraft}
                  onApplied={detail.refetch}
                  compact
                />
              </Show>
              <Show when={props.spaces}>
                <h4>Каналы</h4>
                <Show
                  when={(team().channels ?? []).length > 0}
                  fallback={<OwnerEmpty label="Пусто: каналов нет" />}
                >
                  <table class="owner-table">
                    <thead>
                      <tr>
                        <th>Канал</th>
                        <th>Название</th>
                        <th>Опубликован</th>
                      </tr>
                    </thead>
                    <tbody>
                      <For each={team().channels ?? []}>
                        {(channel) => (
                          <tr>
                            <td>
                              <code>{channel.channel_id}</code>
                            </td>
                            <td>{channel.name ?? <OwnerUnknown />}</td>
                            <td>
                              {channel.published === undefined ? (
                                <OwnerUnknown />
                              ) : channel.published ? (
                                'да'
                              ) : (
                                'нет'
                              )}
                            </td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </Show>
                <h4>Опубликованные пространства</h4>
                <Show
                  when={(team().published_channels ?? []).length > 0}
                  fallback={
                    <OwnerEmpty label="Пусто: опубликованных пространств нет" />
                  }
                >
                  <table class="owner-table">
                    <thead>
                      <tr>
                        <th>Канал</th>
                        <th>Заголовок</th>
                        <th>Подписка</th>
                      </tr>
                    </thead>
                    <tbody>
                      <For each={team().published_channels ?? []}>
                        {(space) => (
                          <tr>
                            <td>
                              <code>{space.channel_id}</code>
                            </td>
                            <td>{space.title ?? <OwnerUnknown />}</td>
                            <td>
                              {space.subscription_policy ?? <OwnerUnknown />}
                            </td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </Show>
              </Show>
            </div>
          )}
        </Show>
      </Show>
    </Show>
  );
}

function ApplicationReview(props: {
  teamId: string;
  applicationId: string;
  accountId?: string;
  onChanged: () => void;
}) {
  const [reason, setReason] = createSignal<OwnerReason>('access_review');
  const makeDraft = (approve: boolean): CommandDraft => ({
    label: approve ? 'Одобрить' : 'Отклонить',
    supported: true,
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'membership',
        input: {
          action: 'review_application',
          team_id: props.teamId,
          application_id: props.applicationId,
          approve,
        },
      },
    },
  });
  return (
    <div class="owner-preview">
      <div>
        Заявка <code>{props.applicationId}</code> от{' '}
        <code>{props.accountId ?? '—'}</code>
      </div>
      <ReasonSelect value={reason()} onChange={setReason} />
      <div class="owner-row-actions">
        <CommandRunner
          draft={() => makeDraft(true)}
          onApplied={props.onChanged}
          compact
        />
        <CommandRunner
          draft={() => makeDraft(false)}
          onApplied={props.onChanged}
          compact
        />
      </div>
    </div>
  );
}
