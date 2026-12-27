import { Button } from '@ui/components/Button';
import { createMemo, createSignal, For, type JSX, Show } from 'solid-js';
import type { OwnerReason } from './client';
import { IncidentTable } from './IncidentTable';
import {
  type CommandDraft,
  CommandRunner,
  ObjectSplit,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import {
  formatCount,
  formatCounted,
  formatDuration,
  OwnerNumber,
  OwnerSource,
  OwnerTime,
  plural,
} from './present';
import {
  lastObservation,
  measuredErrors,
  reasonLabel,
  type Scenario,
  type ServiceMap,
  type ServiceRow,
  type ServiceState,
  STATE_ORDER,
  STATE_VIEW,
  scenarioLabel,
  serviceLabel,
  serviceMapSchema,
  unitForms,
} from './service-map';

const SET_CONTRIBUTION_CAP = 'team_storage.set_member_contribution_cap';
const WINDOWS = [
  { hours: 1, label: 'последний час' },
  { hours: 24, label: '24 часа' },
  { hours: 168, label: '7 дней' },
] as const;
const BYTES_PER_GB = 1_000_000_000;
const PEOPLE = ['человек', 'человека', 'человек'] as const;
const WORKSPACES = ['команда', 'команды', 'команд'] as const;

/** Counters some services keep besides their scenarios. */
const OWN_COUNTER_LABELS: Record<string, string> = {
  teams: 'Команды с конфликтом состава',
  files: 'Незавершённые загрузки с истёкшим сроком',
};

function StateBadge(props: { state: ServiceState }) {
  const view = () => STATE_VIEW[props.state];
  return (
    <span class={`owner-badge ${view().badge}`} title={view().explain}>
      {view().label}
    </span>
  );
}

/**
 * One panel for every service: what it did for people in the window, from the
 * rows the product writes. A service without readable facts says so and never
 * reads as down.
 */
export function Services(props: { search: string }) {
  const owner = useOwnerAdmin();
  const [windowHours, setWindowHours] = createSignal<number>(24);
  const [stateFilter, setStateFilter] = createSignal<ServiceState>();
  const [selected, setSelected] = createSignal<string>();
  const map = useOwnerQuery<ServiceMap>(
    () => `services:map:${windowHours()}`,
    async (ctx) =>
      serviceMapSchema.parse(
        await owner.client().readDomain(ctx, owner.csrf() ?? '', 'services', {
          window_hours: windowHours(),
        })
      )
  );
  const all = createMemo(() => map.data()?.rows ?? []);
  const rows = createMemo(() => {
    const needle = props.search.trim().toLowerCase();
    const wanted = stateFilter();
    return all()
      .filter(
        (row) =>
          (!wanted || row.status === wanted) &&
          (!needle ||
            serviceLabel(row.service).toLowerCase().includes(needle) ||
            row.service.includes(needle) ||
            row.scenarios.some(({ id }) =>
              scenarioLabel(id).toLowerCase().includes(needle)
            ))
      )
      .sort(
        (a, b) => STATE_ORDER.indexOf(a.status) - STATE_ORDER.indexOf(b.status)
      );
  });

  return (
    <section aria-label="Сервисы" class="owner-section owner-stack">
      <div class="owner-card-head">
        <div>
          <h2>Состояние сервисов</h2>
          <p class="owner-note">
            Что каждый сервис сделал для людей за период, по записям рабочей
            базы.{' '}
            <Show when={map.data()?.generated_at}>
              {(at) => (
                <>
                  Посчитано <OwnerTime value={at()} />.
                </>
              )}
            </Show>
          </p>
        </div>
        <div class="owner-row-actions owner-actions-inline">
          <label class="owner-interval">
            Период
            <select
              aria-label="Период карты"
              value={windowHours()}
              onChange={(event) =>
                setWindowHours(Number(event.currentTarget.value))
              }
            >
              <For each={WINDOWS}>
                {({ hours, label }) => <option value={hours}>{label}</option>}
              </For>
            </select>
          </label>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={map.loading()}
            onClick={map.refetch}
          >
            Обновить
          </Button>
        </div>
      </div>
      <Show when={map.error()}>
        {(problem) => (
          <OwnerErrorView error={problem()} onRetry={map.refetch} />
        )}
      </Show>
      <Show when={map.loading() && !map.data()}>
        <OwnerLoading label="Проверяю сервисы…" />
      </Show>
      <Show when={map.data()}>
        {(data) => (
          <>
            <StateFilter
              rows={all()}
              value={stateFilter()}
              onChange={setStateFilter}
            />
            <ObjectSplit
              items={rows()}
              getKey={(row) => row.service}
              listLabel="Сервисы"
              emptyLabel="Нет сервисов с таким условием"
              selectedKey={selected()}
              onSelect={setSelected}
              renderRow={(row) => <ServiceLine row={row} />}
              renderCard={(row) => (
                <ServiceCard row={row} onChanged={map.refetch} />
              )}
            />
            <Show when={data().incidents}>
              {(incidents) => (
                <section class="owner-card owner-stack" aria-label="Ошибки">
                  <h3>Ошибки за период</h3>
                  <IncidentTable incidents={incidents()} />
                </section>
              )}
            </Show>
            <Show when={owner.showSource() && data().gaps.length > 0}>
              <div role="note" class="owner-status">
                Недоступные источники: <code>{data().gaps.join('; ')}</code>
              </div>
            </Show>
          </>
        )}
      </Show>
    </section>
  );
}

function StateFilter(props: {
  rows: ServiceRow[];
  value: ServiceState | undefined;
  onChange: (next: ServiceState | undefined) => void;
}) {
  const count = (state: ServiceState) =>
    props.rows.filter(({ status }) => status === state).length;
  return (
    <div class="owner-stack">
      <div
        class="owner-row-actions owner-actions-inline"
        role="group"
        aria-label="Показать состояние"
      >
        <button
          type="button"
          class="owner-chip"
          aria-pressed={props.value === undefined}
          onClick={() => props.onChange(undefined)}
        >
          Все <strong>{props.rows.length}</strong>
        </button>
        <For each={STATE_ORDER.filter((state) => count(state) > 0)}>
          {(state) => (
            <button
              type="button"
              class="owner-chip"
              aria-pressed={props.value === state}
              title={STATE_VIEW[state].explain}
              onClick={() =>
                props.onChange(props.value === state ? undefined : state)
              }
            >
              {STATE_VIEW[state].label} <strong>{count(state)}</strong>
            </button>
          )}
        </For>
      </div>
      <details class="owner-note">
        <summary>Как понимать состояния</summary>
        <dl class="owner-kv">
          <For each={STATE_ORDER}>
            {(state) => (
              <div>
                <dt>{STATE_VIEW[state].label}</dt>
                <dd>{STATE_VIEW[state].explain}</dd>
              </div>
            )}
          </For>
        </dl>
      </details>
    </div>
  );
}

function ServiceLine(props: { row: ServiceRow }) {
  const errors = () => measuredErrors(props.row);
  return (
    <div class="owner-line">
      <div>
        <div>{serviceLabel(props.row.service)}</div>
        <div class="owner-note">
          ошибок:{' '}
          <OwnerNumber
            value={errors()}
            note="Сервис не записывает ошибки в базу"
          />
        </div>
      </div>
      <StateBadge state={props.row.status} />
    </div>
  );
}

function ServiceCard(props: { row: ServiceRow; onChanged: () => void }) {
  const owner = useOwnerAdmin();
  const measured = () =>
    props.row.scenarios.filter(({ state }) => state !== 'unknown').length;
  const canSetCap = () =>
    (props.row.supported_commands ?? []).some(
      ({ id, executor }) =>
        id === SET_CONTRIBUTION_CAP && executor?.startsWith('local:')
    );
  return (
    <div class="owner-stack">
      <div class="owner-card-head">
        <h3>
          {serviceLabel(props.row.service)}
          <OwnerSource value={props.row.service} />
        </h3>
        <StateBadge state={props.row.status} />
      </div>
      <p>{STATE_VIEW[props.row.status].explain}</p>
      <dl class="owner-kv">
        <div>
          <dt>Что видно</dt>
          <dd>
            <Show
              when={props.row.scenarios.length > 0}
              fallback={
                <OwnerUnknown label="Сценарии этого сервиса сервер не прислал" />
              }
            >
              читается {measured()} из {props.row.scenarios.length}{' '}
              {plural(props.row.scenarios.length, [
                'сценария',
                'сценариев',
                'сценариев',
              ])}
            </Show>
          </dd>
        </div>
        <div>
          <dt>Последнее наблюдение</dt>
          <dd>
            <OwnerTime
              value={lastObservation(props.row)}
              empty={<OwnerUnknown label="не записано" />}
            />
          </dd>
        </div>
        <QueueLine row={props.row} />
        <Show when={OWN_COUNTER_LABELS[props.row.service]}>
          {(label) => (
            <div>
              <dt>{label()}</dt>
              <dd>
                <OwnerNumber value={props.row.errors_24h} />
              </dd>
            </div>
          )}
        </Show>
      </dl>
      <For each={props.row.scenarios}>
        {(scenario) => <ScenarioBlock scenario={scenario} />}
      </For>
      <Show when={owner.showSource() && props.row.observed?.detail}>
        {(detail) => <p class="owner-note">{detail()}</p>}
      </Show>
      <Show when={canSetCap()}>
        <ContributionCap onChanged={props.onChanged} />
      </Show>
    </div>
  );
}

/** The service's own backlog. Services that report queues per scenario have
 *  none here, which is not the same as an empty queue. */
function QueueLine(props: { row: ServiceRow }) {
  const queue = () => props.row.queue;
  return (
    <Show when={queue()?.state !== 'not_applicable' && queue()}>
      {(found) => (
        <div>
          <dt>Общая очередь</dt>
          <dd>
            <Show
              when={found().state !== 'missing'}
              fallback={
                <OwnerUnknown label="источника нет" note="В базе нет очереди" />
              }
            >
              <OwnerNumber value={found().pending} />
              <Show when={(found().pending ?? 0) > 0}>
                , самой старой записи{' '}
                <OwnerNumber
                  value={found().oldest_age_secs}
                  format={(secs) => formatDuration(secs * 1000)}
                  note="Время записи неизвестно"
                />
              </Show>
            </Show>
          </dd>
        </div>
      )}
    </Show>
  );
}

function ScenarioBlock(props: { scenario: Scenario }) {
  const item = () => props.scenario;
  return (
    <section class="owner-scenario" aria-label={scenarioLabel(item().id)}>
      <div class="owner-card-head">
        <h4>
          {scenarioLabel(item().id)}
          <OwnerSource value={item().id} />
        </h4>
        <StateBadge state={item().state} />
      </div>
      <Show
        when={item().state !== 'unknown'}
        fallback={<p class="owner-note">{reasonLabel(item().reason)}</p>}
      >
        <dl class="owner-facts">
          <Fact label="Обработано">
            <OwnerNumber
              value={item().operations}
              format={(value) => formatCounted(value, unitForms(item().unit))}
            />
          </Fact>
          <Fact label="Ошибки">
            <OwnerNumber value={item().errors} />
          </Fact>
          <Show when={item().refused}>
            {(value) => <Fact label="Отказы">{formatCount(value())}</Fact>}
          </Show>
          <Show when={item().unconfirmed}>
            {(value) => (
              <Fact label="Исход неизвестен">{formatCount(value())}</Fact>
            )}
          </Show>
          <Fact label="В очереди">
            <OwnerNumber value={item().pending} />
            <Show when={item().oldest_pending_at}>
              {(at) => (
                <>
                  , с <OwnerTime value={at()} />
                </>
              )}
            </Show>
          </Fact>
          <Fact label="Скорость ответа">
            <Show
              when={item().p50_ms !== null && item().p50_ms !== undefined}
              fallback={<OwnerNumber value={undefined} />}
            >
              <OwnerNumber value={item().p50_ms} format={formatDuration} />, у
              самых медленных 5%{' '}
              <OwnerNumber value={item().p95_ms} format={formatDuration} />
            </Show>
          </Fact>
          <Show when={item().people}>
            {(value) => (
              <Fact label="Кто пользовался">
                {formatCounted(value(), PEOPLE)}
                <Show when={item().workspaces}>
                  {(count) => <>, {formatCounted(count(), WORKSPACES)}</>}
                </Show>
              </Fact>
            )}
          </Show>
          <Fact label="Последний успех">
            <OwnerTime
              value={item().last_ok_at}
              empty={<OwnerUnknown label="не было за период" />}
            />
          </Fact>
          <Show when={item().last_error_at}>
            {(at) => (
              <Fact label="Последняя ошибка">
                <OwnerTime value={at()} />
              </Fact>
            )}
          </Show>
        </dl>
      </Show>
      <OwnerSource value={item().source && `источник: ${item().source}`} />
    </section>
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

/** The one command this map can run: how much storage a member gives a team. */
function ContributionCap(props: { onChanged: () => void }) {
  const [teamId, setTeamId] = createSignal('');
  const [accountId, setAccountId] = createSignal('');
  const [gigabytes, setGigabytes] = createSignal('');
  const [reason, setReason] = createSignal<OwnerReason>('account_management');
  const capBytes = () => Math.round(Number(gigabytes()) * BYTES_PER_GB);
  const isReady = () =>
    teamId().trim() !== '' &&
    accountId().trim() !== '' &&
    gigabytes().trim() !== '' &&
    Number.isSafeInteger(capBytes()) &&
    capBytes() >= 0;
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Показать, что изменится',
    supported: isReady(),
    unsupportedReason: 'Укажите команду, аккаунт и объём в гигабайтах',
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'services',
        input: {
          action: SET_CONTRIBUTION_CAP,
          team_id: teamId().trim(),
          account_id: accountId().trim(),
          cap_bytes: capBytes(),
          confirm: true,
        },
      },
    },
  }));
  return (
    <details class="owner-fieldset">
      <summary>Ограничить вклад участника в место команды</summary>
      <p class="owner-note">
        Общий объём команды пересчитывается сразу. Если занято больше нового
        объёма, команда не сможет загружать файлы, пока не освободит место.
        Чтение, выгрузка и личные файлы продолжат работать, ничего не удалится.
      </p>
      <div class="owner-form owner-form-grid">
        <label>
          ID команды
          <input
            aria-label="Команда"
            placeholder="Из карточки команды"
            value={teamId()}
            onInput={(event) => setTeamId(event.currentTarget.value)}
          />
        </label>
        <label>
          ID аккаунта участника
          <input
            aria-label="Учётная запись"
            placeholder="Из карточки человека"
            value={accountId()}
            onInput={(event) => setAccountId(event.currentTarget.value)}
          />
        </label>
        <label>
          Вклад не больше, ГБ
          <input
            type="number"
            min="0"
            aria-label="Потолок в гигабайтах"
            value={gigabytes()}
            onInput={(event) => setGigabytes(event.currentTarget.value)}
          />
        </label>
        <label>
          Причина для журнала
          <select
            aria-label="Основание команды"
            value={reason()}
            onChange={(event) =>
              setReason(event.currentTarget.value as OwnerReason)
            }
          >
            <option value="account_management">Обслуживание аккаунта</option>
            <option value="entitlement_change">Изменение доступа</option>
            <option value="security_review">Проверка безопасности</option>
          </select>
        </label>
      </div>
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </details>
  );
}
