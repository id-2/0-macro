import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  CommandRunner,
  formatUnknown,
  ObjectSplit,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
  type CommandDraft,
} from './OwnerAdmin';
import type { OwnerReason } from './client';

type ServiceRow = {
  service: string;
  observed?: { state?: string; detail?: string };
  coverage?: { state?: string; detail?: string };
  errors_24h?: number | null;
  latency_ms?: { p50?: number | null; p95?: number | null } | null;
  queue?: { state?: string; pending?: number; oldest_age_secs?: number | null; reason?: string };
  affected_people?: number | null;
  applicable_limits?: Array<{ resource?: string; unit?: string; window?: string; note?: string }>;
  supported_commands?: Array<{
    id?: string;
    executor?: string;
    unit?: string;
    scope?: string;
    confirmation?: string;
    expected_effect?: string;
  }>;
  observation_only?: { reason?: string };
  gaps?: string[];
};

type ServicesMap = {
  rows?: ServiceRow[];
  gaps?: string[];
  window_hours?: number;
  generated_at?: string;
};

const SET_CONTRIBUTION_CAP = 'team_storage.set_member_contribution_cap';

/**
 * Services map (R61) + supported commands (R62-R64, AE15). Only commands the
 * map advertises with a local executor can run; anything else — including
 * observation-only services — is refused with the reason, never faked.
 */
export function Services(props: { search: string }) {
  const owner = useOwnerAdmin();
  const [windowHours, setWindowHours] = createSignal(24);
  const map = useOwnerQuery<ServicesMap>(
    () => `services:map:${windowHours()}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'services', {
          window_hours: windowHours(),
        })
        .then((page) => {
          owner.setFreshness(`карта от ${new Date().toLocaleTimeString()}`);
          return page as ServicesMap;
        })
  );
  const [selected, setSelected] = createSignal<string | undefined>(undefined);
  const rows = createMemo(() => {
    const needle = props.search.trim().toLowerCase();
    const all = map.data()?.rows ?? [];
    if (!needle) return all;
    return all.filter((row) => row.service.toLowerCase().includes(needle));
  });

  return (
    <section aria-label="Сервисы" class="owner-section">
      <h2>Сервисы</h2>
      <label class="owner-interval">
        Окно, ч
        <select
          aria-label="Окно карты"
          value={windowHours()}
          onChange={(event) => setWindowHours(Number(event.currentTarget.value))}
        >
          <option value={1}>1</option>
          <option value={24}>24</option>
          <option value={168}>168</option>
        </select>
      </label>
      <Show when={!map.loading()} fallback={<OwnerLoading label="Загружаю карту сервисов…" />}>
        <Show
          when={!map.error()}
          fallback={<OwnerErrorView error={map.error()!} onRetry={map.refetch} />}
        >
          <Show when={(map.data()?.gaps ?? []).length > 0}>
            <div role="note" class="owner-status">
              Пробелы источника: {(map.data()?.gaps ?? []).join('; ')}
            </div>
          </Show>
          <ObjectSplit
            items={rows()}
            getKey={(row) => row.service}
            listLabel="Сервисы"
            emptyLabel="Пусто: сервисы не найдены"
            selectedKey={selected()}
            onSelect={setSelected}
            renderRow={(row) => (
              <div>
                <div>{row.service}</div>
                <div class="owner-note">
                  {row.observed?.state ?? 'состояние неизвестно'} · ошибок за 24 ч:{' '}
                  {row.errors_24h ?? <OwnerUnknown note="Число ошибок неизвестно" />}
                </div>
              </div>
            )}
            renderCard={(row) => <ServiceCard row={row} onChanged={map.refetch} />}
          />
        </Show>
      </Show>
    </section>
  );
}

function ServiceCard(props: { row: ServiceRow; onChanged: () => void }) {
  const row = props.row;
  const commands = () => row.supported_commands ?? [];
  return (
    <div>
      <h3>{row.service}</h3>
      <dl class="owner-kv">
        <div>
          <dt>Наблюдение</dt>
          <dd>
            {row.observed?.state ?? <OwnerUnknown note="Наблюдений нет" />}{' '}
            <span class="owner-note">{row.observed?.detail ?? ''}</span>
          </dd>
        </div>
        <div>
          <dt>Покрытие</dt>
          <dd>
            {row.coverage?.state ?? <OwnerUnknown note="Покрытие неизвестно" />}{' '}
            <span class="owner-note">{row.coverage?.detail ?? ''}</span>
          </dd>
        </div>
        <div>
          <dt>Ошибки за 24 ч</dt>
          <dd>
            {row.errors_24h === null || row.errors_24h === undefined ? (
              <OwnerUnknown note="Число ошибок неизвестно — это не ноль" />
            ) : (
              row.errors_24h
            )}
          </dd>
        </div>
        <div>
          <dt>Задержка p95, мс</dt>
          <dd>{formatUnknown(row.latency_ms?.p95)}</dd>
        </div>
        <div>
          <dt>Очередь</dt>
          <dd>
            {row.queue?.state ?? <OwnerUnknown note="Состояние очереди неизвестно" />}{' '}
            {row.queue?.pending ?? '—'}
            <Show when={row.queue?.oldest_age_secs === null || row.queue?.oldest_age_secs === undefined}>
              {' '}
              <OwnerUnknown note="Возраст старейшей записи неизвестен, не ноль" />
            </Show>
          </dd>
        </div>
        <div>
          <dt>Затронуто людей</dt>
          <dd>
            {row.affected_people === null || row.affected_people === undefined ? (
              <OwnerUnknown />
            ) : (
              row.affected_people
            )}
          </dd>
        </div>
      </dl>
      <Show when={row.observation_only}>
        {(note) => (
          <div role="note" class="owner-status">
            Только наблюдение: {note().reason ?? 'команды выполняются не с карты сервисов'}
          </div>
        )}
      </Show>
      <h4>Поддерживаемые команды</h4>
      <Show
        when={commands().length > 0}
        fallback={<OwnerEmpty label="Пусто: у сервиса нет исполняемых команд" />}
      >
        <For each={commands()}>
          {(command) => (
            <ServiceCommandBlock command={command} onChanged={props.onChanged} />
          )}
        </For>
      </Show>
    </div>
  );
}

function ServiceCommandBlock(props: {
  command: {
    id?: string;
    executor?: string;
    confirmation?: string;
    expected_effect?: string;
  };
  onChanged: () => void;
}) {
  const supported =
    props.command.id === SET_CONTRIBUTION_CAP &&
    (props.command.executor ?? '').startsWith('local:');
  const [teamId, setTeamId] = createSignal('');
  const [accountId, setAccountId] = createSignal('');
  const [cap, setCap] = createSignal('');
  const [reason, setReason] = createSignal<OwnerReason>('account_management');
  const draft = createMemo<CommandDraft>(() => ({
    label: 'Установить потолок вклада',
    supported:
      supported && teamId().trim().length > 0 && accountId().trim().length > 0 && cap().trim().length > 0,
    unsupportedReason: !supported
      ? `Команда ${props.command.id ?? '—'} не имеет локального исполнителя: выполнение отказано`
      : 'Укажите команду, учётную запись и потолок в байтах',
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
          cap_bytes: Number(cap()),
          confirm: true,
        },
      },
    },
  }));
  return (
    <div class="owner-preview">
      <div class="owner-preview-title">
        <code>{props.command.id ?? '—'}</code>
      </div>
      <div class="owner-note">{props.command.expected_effect ?? ''}</div>
      <div class="owner-note">Подтверждение: {props.command.confirmation ?? '—'}</div>
      <div class="owner-form">
        <label>
          Команда (team_id)
          <input aria-label="Команда" value={teamId()} onInput={(e) => setTeamId(e.currentTarget.value)} />
        </label>
        <label>
          Учётная запись (account_id)
          <input aria-label="Учётная запись" value={accountId()} onInput={(e) => setAccountId(e.currentTarget.value)} />
        </label>
        <label>
          Потолок, байты
          <input aria-label="Потолок в байтах" value={cap()} onInput={(e) => setCap(e.currentTarget.value)} />
        </label>
        <label>
          Основание
          <select
            aria-label="Основание команды"
            value={reason()}
            onChange={(e) => setReason(e.currentTarget.value as OwnerReason)}
          >
            <option value="account_management">account_management</option>
            <option value="entitlement_change">entitlement_change</option>
            <option value="security_review">security_review</option>
          </select>
        </label>
      </div>
      <CommandRunner draft={draft} onApplied={props.onChanged} compact />
    </div>
  );
}
