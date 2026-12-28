import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { AccountLiveQuotas, AccountModels } from './AccountModels';
import type { OwnerReason } from './client';
import {
  fromLocalInput,
  MomentInput,
  Pager,
  PersonName,
  PlanSelect,
  ReasonSelect,
  toLocalInput,
} from './controls';
import {
  accountStatusName,
  companyStatusName,
  deviceName,
  planName,
  reasonName,
  roleName,
} from './labels';
import {
  type CommandDraft,
  CommandRunner,
  ObjectSplit,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { formatCount, OwnerNumber, OwnerSource, OwnerTime } from './present';

type Assignment = {
  assignment_id: string;
  plan_tier?: string;
  starts_at?: string;
  ends_at?: string;
  revoked_at?: string | null;
  reason?: string | null;
};

// Wire rows are projected JSON; every field is optional at the boundary so a
// missing source never renders as zero/inactive.
export type AccountRow = {
  account_id: string;
  status?: string;
  created_at?: string;
  registered_at?: string | null;
  last_seen_at?: string | null;
  connected?: boolean;
  handle?: string | null;
  display_name?: string | null;
  profiles?: Array<{ email_hint?: string | null; primary?: boolean }>;
  entitlement?: {
    plan_tier?: string;
    subscribed?: boolean;
    source?: string;
    expires_at?: string | null;
  } | null;
  company_status?: string;
  teams?: string[];
  workspaces?: Array<{
    team_id: string;
    name?: string;
    role?: string;
    archived?: boolean;
  }>;
  passkeys?: number;
  assignments?: Assignment[];
};

type Page<T> = { items: T[]; next_offset: number | null };

const PAGE_SIZE = 25;
const DAY_MS = 24 * 3600 * 1000;

function LastVisit(props: { account: AccountRow }) {
  return (
    <Switch fallback={<OwnerTime value={props.account.last_seen_at} />}>
      <Match when={props.account.last_seen_at === undefined}>
        <OwnerUnknown
          label="посещения не прочитаны"
          note="Сервер не вернул время последнего посещения"
        />
      </Match>
      <Match when={props.account.last_seen_at === null}>
        <OwnerUnknown
          label="посещений не записано"
          note="Отметка появляется, когда человек открывает приложение"
        />
      </Match>
      <Match when={props.account.connected}>
        <span class="owner-badge owner-badge-ok">В сети за последний час</span>
      </Match>
    </Switch>
  );
}

export function PeopleList(props: { search: string }) {
  const owner = useOwnerAdmin();
  // A new search starts from its first page.
  const [page, setPage] = createSignal({ search: '', offset: 0 });
  const [selected, setSelected] = createSignal<string | undefined>(
    owner.personTarget()
  );
  const search = () => props.search.trim();
  const offset = () => (page().search === search() ? page().offset : 0);
  const query = createMemo(() => {
    const target = owner.personTarget();
    if (target) return { view: 'accounts', account_id: target };
    return {
      view: 'accounts',
      ...(search() ? { search: search() } : {}),
      limit: PAGE_SIZE,
      offset: offset(),
    };
  });
  const result = useOwnerQuery<Page<AccountRow>>(
    () => `directory:${JSON.stringify(query())}`,
    async (ctx) =>
      (await owner
        .client()
        .readDomain(
          ctx,
          owner.csrf() ?? '',
          'directory',
          query()
        )) as Page<AccountRow>
  );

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
        <div class="owner-stack">
          <Show when={owner.personTarget()}>
            <div class="owner-row-actions owner-actions-inline">
              <span class="owner-note">Показан один человек.</span>
              <button
                type="button"
                class="owner-btn"
                onClick={() => {
                  setSelected(undefined);
                  owner.showEveryone();
                }}
              >
                Показать всех
              </button>
            </div>
          </Show>
          <ObjectSplit
            items={result.data()?.items ?? []}
            getKey={(item) => item.account_id}
            listLabel="Люди"
            emptyLabel="Никого не нашлось"
            selectedKey={selected()}
            onSelect={setSelected}
            renderRow={(item) => (
              <div>
                <PersonName person={item} />
                <div class="owner-note">
                  {item.status ? (
                    accountStatusName(item.status)
                  ) : (
                    <OwnerUnknown label="статус неизвестен" />
                  )}
                  {' · '}
                  <Show when={item.last_seen_at && !item.connected}>
                    посещение{' '}
                  </Show>
                  <LastVisit account={item} />
                  <OwnerSource value={item.account_id} />
                </div>
              </div>
            )}
            renderCard={(item) => <PersonCard account={item} />}
          />
          <Show when={!owner.personTarget()}>
            <Pager
              offset={offset()}
              size={PAGE_SIZE}
              shown={result.data()?.items.length ?? 0}
              next={result.data()?.next_offset}
              onChange={(next) => {
                setSelected(undefined);
                setPage({ search: search(), offset: next });
              }}
            />
          </Show>
        </div>
      </Show>
    </Show>
  );
}

function PersonCard(props: { account: AccountRow }) {
  const owner = useOwnerAdmin();
  // Plan assignments come only with a single account, so a row of the list
  // cannot tell "none" from "not asked".
  const detail = useOwnerQuery<Page<AccountRow>>(
    () => `directory:account:${props.account.account_id}`,
    async (ctx) =>
      (await owner.client().readDomain(ctx, owner.csrf() ?? '', 'directory', {
        view: 'accounts',
        account_id: props.account.account_id,
      })) as Page<AccountRow>
  );
  const account = (): AccountRow =>
    detail
      .data()
      ?.items.find((item) => item.account_id === props.account.account_id) ??
    props.account;

  return (
    <div class="owner-stack">
      <h3>
        <PersonName person={account()} />
      </h3>
      <OwnerSource value={account().account_id} />
      <dl class="owner-kv">
        <Fact label="Статус">
          <Show when={account().status} fallback={<OwnerUnknown />}>
            {(status) => (
              <>
                {accountStatusName(status())}
                <OwnerSource value={status()} />
              </>
            )}
          </Show>
        </Fact>
        <Fact label="Дата регистрации">
          <OwnerTime value={account().registered_at} />
        </Fact>
        <Show when={isLater(account().created_at, account().registered_at)}>
          <Fact label="Учётная запись создана">
            <OwnerTime value={account().created_at} />{' '}
            <span class="owner-note">
              позже регистрации: старых пользователей перенесли в новые записи
            </span>
          </Fact>
        </Show>
        <Fact label="Последнее посещение">
          <LastVisit account={account()} />
          <Show when={account().connected}>
            {' '}
            <span class="owner-note">
              отметка <OwnerTime value={account().last_seen_at} />
            </span>
          </Show>
        </Fact>
        <Fact label="Компания">
          <Show when={account().company_status} fallback={<OwnerUnknown />}>
            {(status) => companyStatusName(status())}
          </Show>
        </Fact>
        <Fact label="Команды">
          <Workspaces account={account()} />
        </Fact>
      </dl>
      <div class="owner-row-actions owner-actions-inline">
        <button
          type="button"
          class="owner-btn"
          onClick={() => owner.openAllocations('account', account().account_id)}
        >
          Открыть лимиты аккаунта
        </button>
      </div>
      <Activity accountId={props.account.account_id} />
      <section aria-label="Тариф" class="owner-stack">
        <h4>Назначения тарифа</h4>
        <Switch>
          <Match when={detail.loading()}>
            <OwnerLoading label="Загружаю назначения…" />
          </Match>
          <Match when={detail.error()}>
            {(error) => (
              <OwnerErrorView error={error()} onRetry={detail.refetch} />
            )}
          </Match>
          <Match when={account().assignments}>
            {(assignments) => (
              <>
                <Assignments
                  accountId={props.account.account_id}
                  assignments={assignments()}
                  onChanged={detail.refetch}
                />
                <AssignPlan
                  accountId={props.account.account_id}
                  status={account().status}
                  assignments={assignments()}
                  onChanged={detail.refetch}
                />
              </>
            )}
          </Match>
          <Match when={true}>
            <OwnerUnknown label="Сервер не вернул назначения" />
          </Match>
        </Switch>
      </section>
      <AccountModels account={account()} />
      <AccountLiveQuotas accountId={props.account.account_id} />
    </div>
  );
}

function Fact(props: { label: string; children: JSX.Element }) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd>{props.children}</dd>
    </div>
  );
}

function isLater(value?: string | null, than?: string | null): boolean {
  if (!value || !than) return false;
  return Date.parse(value) - Date.parse(than) > DAY_MS;
}

function Workspaces(props: { account: AccountRow }) {
  return (
    <Show
      when={props.account.workspaces}
      fallback={
        <Show
          when={props.account.teams}
          fallback={<OwnerUnknown note="Состав команд неизвестен" />}
        >
          {(teams) => <>{formatCount(teams().length)}</>}
        </Show>
      }
    >
      {(workspaces) => (
        <For each={workspaces()} fallback="Ни в одной команде">
          {(team) => (
            <div>
              {team.name ?? 'Без названия'}
              <span class="owner-note">
                {' · '}
                {team.role ? roleName(team.role) : 'роль неизвестна'}
                {team.archived ? ' · в архиве' : ''}
              </span>
              <OwnerSource value={team.team_id} />
            </div>
          )}
        </For>
      )}
    </Show>
  );
}

type ActivityRead = {
  signins?: {
    unknown?: string;
    count?: number;
    refused?: number;
    last_at?: string | null;
    recorded_since?: string;
  };
  devices?: Array<{
    kind: string;
    count: number;
    registered_at?: string | null;
    last_used_at?: string | null;
  }>;
  passkeys?: { count: number; last_used_at?: string | null };
};

const WINDOW_HOURS = { '24h': 24, '7d': 24 * 7, '30d': 24 * 30 } as const;
const WINDOW_LABELS = {
  '24h': 'за сутки',
  '7d': 'за 7 дней',
  '30d': 'за 30 дней',
} as const;

/** Sign-ins and devices of one person over the page's period. */
function Activity(props: { accountId: string }) {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery<ActivityRead>(
    () => `activity:${props.accountId}:${owner.interval()}`,
    async (ctx) =>
      (await owner.client().readDomain(ctx, owner.csrf() ?? '', 'directory', {
        view: 'activity',
        account_id: props.accountId,
        window_hours: WINDOW_HOURS[owner.interval()],
      })) as ActivityRead
  );
  const signins = () => {
    const found = result.data()?.signins;
    return found && !found.unknown ? found : undefined;
  };
  const isPartial = () => {
    const since = signins()?.recorded_since;
    const start = Date.now() - WINDOW_HOURS[owner.interval()] * 3600 * 1000;
    return !!since && Date.parse(since) > start;
  };

  return (
    <section aria-label="Входы и устройства" class="owner-stack">
      <h4>Входы и устройства</h4>
      <Switch>
        <Match when={result.loading()}>
          <OwnerLoading label="Загружаю входы…" />
        </Match>
        <Match when={result.error()}>
          {(error) => (
            <OwnerErrorView error={error()} onRetry={result.refetch} />
          )}
        </Match>
        <Match when={result.data()}>
          {(data) => (
            <>
              <dl class="owner-kv">
                <Fact label={`Входы ${WINDOW_LABELS[owner.interval()]}`}>
                  <OwnerNumber
                    value={signins()?.count}
                    note={
                      data().signins?.unknown === 'not_recorded'
                        ? 'Журнал входов ещё пуст'
                        : 'Журнал входов не прочитан'
                    }
                  />
                  <Show when={isPartial()}>
                    {' '}
                    <span class="owner-note">
                      журнал ведётся с{' '}
                      <OwnerTime value={signins()?.recorded_since} />, более
                      ранние входы не сосчитаны
                    </span>
                  </Show>
                </Fact>
                <Fact
                  label={`Отказы во входе ${WINDOW_LABELS[owner.interval()]}`}
                >
                  <OwnerNumber value={signins()?.refused} />
                </Fact>
                <Fact label="Последний вход">
                  <OwnerTime
                    value={signins()?.last_at}
                    empty={<OwnerUnknown label="не записан" />}
                  />
                </Fact>
                <Fact label="Ключи входа">
                  <OwnerNumber value={data().passkeys?.count} />
                  <Show when={data().passkeys?.last_used_at}>
                    {(at) => (
                      <span class="owner-note">
                        {' '}
                        последний раз <OwnerTime value={at()} />
                      </span>
                    )}
                  </Show>
                </Fact>
                <Fact label="Телефоны">
                  <Show when={data().devices} fallback={<OwnerUnknown />}>
                    {(devices) => (
                      <For
                        each={devices()}
                        fallback="Мобильное приложение с уведомлениями не подключено"
                      >
                        {(device) => (
                          <div>
                            {deviceName(device.kind)}: {device.count}
                            <span class="owner-note">
                              {' · подключён '}
                              <OwnerTime value={device.registered_at} />
                              <Show when={device.last_used_at}>
                                {(at) => (
                                  <>
                                    {' · использован '}
                                    <OwnerTime value={at()} />
                                  </>
                                )}
                              </Show>
                            </span>
                          </div>
                        )}
                      </For>
                    )}
                  </Show>
                </Fact>
              </dl>
              <p class="owner-note">
                Браузер и настольное приложение при входе не записываются,
                поэтому здесь их нет.
              </p>
            </>
          )}
        </Match>
      </Switch>
    </section>
  );
}

function assignmentState(assignment: Assignment): string {
  if (assignment.revoked_at) return 'Отозвано';
  const now = Date.now();
  if (assignment.starts_at && Date.parse(assignment.starts_at) > now)
    return 'Начнётся позже';
  if (assignment.ends_at && Date.parse(assignment.ends_at) <= now)
    return 'Закончилось';
  return 'Действует';
}

const isOpen = (assignment: Assignment) =>
  ['Действует', 'Начнётся позже'].includes(assignmentState(assignment));

function Assignments(props: {
  accountId: string;
  assignments: Assignment[];
  onChanged: () => void;
}) {
  return (
    <Show
      when={props.assignments.length > 0}
      fallback={<OwnerEmpty label="Вручную тариф не назначали" />}
    >
      <div class="owner-table-scroll">
        <table class="owner-table">
          <thead>
            <tr>
              <th>Тариф</th>
              <th>Состояние</th>
              <th>Начало</th>
              <th>Конец</th>
              <th>Основание</th>
            </tr>
          </thead>
          <tbody>
            <For each={props.assignments}>
              {(assignment) => (
                <tr>
                  <td>
                    {assignment.plan_tier ? (
                      planName(assignment.plan_tier)
                    ) : (
                      <OwnerUnknown />
                    )}
                    <OwnerSource value={assignment.assignment_id} />
                  </td>
                  <td>
                    {assignmentState(assignment)}
                    <Show when={assignment.revoked_at}>
                      {(at) => (
                        <div class="owner-note">
                          <OwnerTime value={at()} />
                        </div>
                      )}
                    </Show>
                    <Show when={isOpen(assignment)}>
                      <RevokeAssignment
                        accountId={props.accountId}
                        assignmentId={assignment.assignment_id}
                        onChanged={props.onChanged}
                      />
                    </Show>
                  </td>
                  <td>
                    <OwnerTime value={assignment.starts_at} />
                  </td>
                  <td>
                    <OwnerTime value={assignment.ends_at} />
                  </td>
                  <td>
                    {assignment.reason ? (
                      reasonName(assignment.reason)
                    ) : (
                      <OwnerUnknown label="не записано" />
                    )}
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
    </Show>
  );
}

const DURATIONS = [
  { label: '7 дней', days: 7 },
  { label: '30 дней', days: 30 },
  { label: '90 дней', days: 90 },
  { label: 'Год', days: 365 },
] as const;

function AssignPlan(props: {
  accountId: string;
  status: string | undefined;
  assignments: Assignment[];
  onChanged: () => void;
}) {
  const [tier, setTier] = createSignal('rox_pilot');
  const [starts, setStarts] = createSignal(toLocalInput(new Date()));
  const [ends, setEnds] = createSignal(
    toLocalInput(new Date(Date.now() + 30 * DAY_MS))
  );
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');

  const range = () => {
    const from = fromLocalInput(starts());
    const until = fromLocalInput(ends());
    return from && until ? { from, until } : undefined;
  };
  const problem = (): string | undefined => {
    if (props.status && props.status !== 'active')
      return 'Тариф назначают только активному аккаунту';
    const asked = range();
    if (!asked) return 'Укажите начало и конец действия тарифа';
    if (asked.from >= asked.until) return 'Конец должен быть позже начала';
    if (Date.parse(asked.until) <= Date.now()) return 'Этот срок уже прошёл';
    const clash = props.assignments.some(
      (item) =>
        isOpen(item) &&
        !!item.starts_at &&
        !!item.ends_at &&
        Date.parse(item.starts_at) < Date.parse(asked.until) &&
        Date.parse(item.ends_at) > Date.parse(asked.from)
    );
    return clash
      ? 'На эти даты тариф уже назначен. Сначала отзовите его или выберите другие даты'
      : undefined;
  };
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Проверить назначение',
    supported: !problem(),
    unsupportedReason: problem(),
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
          starts_at: range()?.from ?? '',
          ends_at: range()?.until ?? '',
        },
      },
    },
  }));
  const setDuration = (days: number) => {
    const from = new Date(starts());
    const start = Number.isNaN(from.getTime()) ? new Date() : from;
    setStarts(toLocalInput(start));
    setEnds(toLocalInput(new Date(start.getTime() + days * DAY_MS)));
  };

  return (
    <div class="owner-stack">
      <h4>Назначить тариф</h4>
      <p class="owner-note">
        Меняет доступ на выбранный срок. Подписку и списания не трогает: после
        окончания снова действует подписка человека или бесплатный тариф.
      </p>
      <div class="owner-form owner-form-grid">
        <PlanSelect value={tier()} onChange={setTier} />
        <MomentInput label="Начало" value={starts()} onChange={setStarts} />
        <MomentInput
          label="Конец"
          value={ends()}
          min={starts()}
          onChange={setEnds}
        />
        <ReasonSelect value={reason()} onChange={setReason} />
      </div>
      <div class="owner-row-actions owner-actions-inline">
        <span class="owner-note">Срок от начала:</span>
        <For each={DURATIONS}>
          {(item) => (
            <button
              type="button"
              class="owner-chip"
              onClick={() => setDuration(item.days)}
            >
              {item.label}
            </button>
          )}
        </For>
      </div>
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </div>
  );
}

function RevokeAssignment(props: {
  accountId: string;
  assignmentId: string;
  onChanged: () => void;
}) {
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Проверить отзыв',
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
      <summary>Отозвать</summary>
      <div class="owner-form">
        <ReasonSelect value={reason()} onChange={setReason} />
      </div>
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </details>
  );
}
