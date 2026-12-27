import { Button } from '@ui/components/Button';
import { createMemo, createSignal, For, Show } from 'solid-js';
import type {
  SupplyDashboard,
  SupplyPoolRow,
  UpstreamSourceRow,
} from './client';
import { windowName } from './labels';
import {
  type CommandDraft,
  CommandRunner,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

/** What still keeps a pool from serving requests, if anything. */
function nextStep(pool: SupplyPoolRow): string | undefined {
  if (!pool.enabled) return 'Включите пул';
  if (!pool.sources.length) return 'Добавьте источник';
  if (!pool.sources.some((source) => source.route_provider)) {
    return 'Привяжите источник к маршруту шлюза';
  }
  if (pool.sources.every((source) => source.status === 'paused')) {
    return 'Включите хотя бы один источник';
  }
  return undefined;
}

function PoolsSummary(props: {
  pools: readonly SupplyPoolRow[];
  live: boolean;
  onOpen: (pool: SupplyPoolRow, trigger: HTMLElement) => void;
}) {
  return (
    <div class="owner-table-scroll">
      <table class="owner-table" aria-label="Сводка пулов">
        <thead>
          <tr>
            <th>Пул</th>
            <th>Источники</th>
            <th>Остаток</th>
            <th>Окно</th>
            <th>Что дальше</th>
          </tr>
        </thead>
        <tbody>
          <For each={props.pools}>
            {(pool) => (
              <tr>
                <td>
                  <button
                    type="button"
                    class="owner-chip"
                    onClick={(event) => props.onOpen(pool, event.currentTarget)}
                  >
                    {pool.name}
                  </button>
                </td>
                <td>
                  привязано{' '}
                  {pool.sources.filter((s) => s.route_provider).length} из{' '}
                  {pool.sources.length}
                </td>
                <td>
                  <Show
                    when={props.live && pool.telemetry_live && pool.capacity}
                    fallback={
                      <OwnerUnknown
                        label="неизвестен"
                        note="Шлюз не прислал свежие данные об этом пуле"
                      />
                    }
                  >
                    {(cap) => (
                      <>
                        {formatPoolAmount(pool.unit, cap().remaining)} из{' '}
                        {formatPoolAmount(pool.unit, cap().effective_cap)}
                      </>
                    )}
                  </Show>
                </td>
                <td>{windowName(pool.window_kind)}</td>
                <td>{nextStep(pool) ?? 'Настроен'}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  );
}

const DIRECT_PROVIDER = 'Прямое подключение в шлюзе Rox';
const PROVIDERS = [
  ['custom_openai', DIRECT_PROVIDER, 'api_key'],
  ['openai_api', 'OpenAI API', 'api_key'],
  ['anthropic_api', 'Anthropic API', 'api_key'],
  ['gemini_api', 'Google Gemini API', 'api_key'],
  ['claude_max', 'Claude Max', 'subscription'],
  ['chatgpt_pro_200', 'ChatGPT Pro $200', 'subscription'],
  ['google_ultra', 'Google AI Ultra', 'subscription'],
  ['opencode_go', 'OpenCode Go', 'subscription'],
  ['custom_openai', DIRECT_PROVIDER, 'free_upstream'],
  ['gemini_free', 'Gemini Free Tier', 'free_upstream'],
] as const;
const SOURCE_STATUS = {
  healthy: 'Доступен',
  degraded: 'Ограничен',
  cooldown: 'Пауза после отказа поставщика',
  exhausted: 'Исчерпан',
  auth_expired: 'Нет доступа',
  paused: 'Приостановлен',
} satisfies Record<UpstreamSourceRow['status'], string>;
const ROUTING = [
  ['least_used', 'Сначала наименее загруженный'],
  ['fill_first', 'Заполнять по очереди'],
  ['priority_order', 'По приоритету'],
  ['round_robin', 'Чередовать'],
] as const;
const WINDOWS = ['5h', '24h', '7d', '30d', 'unlimited'] as const;
const MAX_I32 = 2_147_483_647;
const UUID = /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i;
type SupplyEditor =
  | { kind: 'pool'; pool?: SupplyPoolRow }
  | { kind: 'source'; pool: SupplyPoolRow; source?: UpstreamSourceRow }
  | { kind: 'command'; draft: CommandDraft };

export function formatPoolAmount(unit: string, value: number): string {
  if (unit === 'usd') return `$${value.toFixed(2)}`;
  return `${Number.isInteger(value) ? value : value.toFixed(2).replace(/0$/, '')} ${unit.toUpperCase()}`;
}

export function overcommitBadgeClass(state: string): string {
  if (state === 'guaranteed') return 'owner-badge owner-badge-ok';
  if (state === 'pooled_ok') return 'owner-badge owner-badge-warn';
  return 'owner-badge owner-badge-danger';
}

function sourceCommand(
  label: string,
  input: Record<string, unknown>,
  reason: 'policy_change' | 'incident_response' = 'policy_change'
): CommandDraft {
  return {
    label,
    supported: true,
    command: {
      command_id: '',
      reason,
      action: { kind: 'change', domain: 'supply', input },
    },
  };
}

function integerIn(raw: string, min: number, max: number) {
  const n = Number(raw);
  return raw.trim() !== '' && Number.isInteger(n) && n >= min && n <= max;
}

/** Mirrors Auth's `valid_window_cap_usd`: a whole, positive, safe micro-USD amount. */
function validWindowCapUsd(usd: number) {
  const micro = usd * 1_000_000;
  const rounded = Math.round(micro);
  return (
    Number.isFinite(usd) &&
    rounded >= 1 &&
    rounded <= Number.MAX_SAFE_INTEGER &&
    Math.abs(micro - rounded) <= Math.max(Math.abs(micro), 1) * 1e-9
  );
}

function formatWindowCap(value: number | null | undefined) {
  return value == null ? 'не задан' : `$${Number(value.toFixed(6))}`;
}

/**
 * The `upsert_source` field for one window ceiling: omitted keeps the stored
 * value, `null` clears it, a number replaces it.
 */
function windowCapPatch(
  key: 'daily_cap_usd' | 'monthly_cap_usd',
  raw: string,
  stored: number | null | undefined
): Record<string, number | null> {
  const text = raw.trim();
  if (!text) return stored == null ? {} : { [key]: null };
  const usd = Number(text);
  return usd === stored ? {} : { [key]: usd };
}

export function SupplyPools(props: { search: string }) {
  const owner = useOwnerAdmin();
  const dashboard = useOwnerQuery<SupplyDashboard>(
    () => 'supply:dashboard',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'supply', { view: 'dashboard' })
        .then((page) => page as SupplyDashboard)
  );
  const pools = createMemo(() => dashboard.data()?.pools ?? []);
  const freePool = createMemo(() =>
    pools().find((p) => p.pool_id === dashboard.data()?.free_fallback_pool_id)
  );
  const primary = createMemo(() => {
    const q = props.search.trim().toLowerCase();
    return pools().filter(
      (pool) =>
        pool.pool_role === 'primary' &&
        (!q ||
          [pool.name, pool.pool_id].some((v) => v.toLowerCase().includes(q)) ||
          pool.sources.some(
            (s) =>
              s.display_name.toLowerCase().includes(q) ||
              s.models.some((m) => m.toLowerCase().includes(q))
          ))
    );
  });
  const [editor, setEditor] = createSignal<SupplyEditor>();
  let editorRegion!: HTMLElement;
  let returnFocus: HTMLElement | undefined;
  const openEditor = (selection: SupplyEditor, trigger: HTMLElement) => {
    returnFocus = trigger;
    setCreated(undefined);
    setEditor(selection);
    editorRegion.focus();
  };
  const closeEditor = () => {
    setEditor(undefined);
    returnFocus?.focus();
    returnFocus = undefined;
  };
  const [created, setCreated] = createSignal<string>();
  const applied = () => dashboard.refetch();
  // The new row is in the list: an open "new" form would call its own id taken.
  const appliedNew = (what: string) => () => {
    closeEditor();
    setCreated(what);
    dashboard.refetch();
  };

  const renderPool = (pool: SupplyPoolRow) => {
    const free = pool.pool_role === 'fallback_free';
    const live = () =>
      dashboard.data()?.telemetry_state === 'live' &&
      pool.telemetry_live === true;
    const sources = createMemo(() =>
      free
        ? [...pool.sources].sort((a, b) => a.priority - b.priority)
        : pool.sources
    );
    return (
      <article
        class={`owner-card owner-stack ${free ? 'owner-card-free' : ''}`}
      >
        <div class="owner-card-head">
          <div>
            <h3>{pool.name}</h3>
            <p class="owner-note">
              {pool.enabled ? 'Включён' : 'Выключен'} ·{' '}
              {live() && pool.healthy_sources !== undefined
                ? `${pool.healthy_sources} из ${sources().filter((source) => source.telemetry_live).length} доступно`
                : 'доступность неизвестна'}
              {free
                ? ` · ${pool.soft_rpm_per_user === null || pool.soft_rpm_per_user === undefined ? 'личный предел не задан' : `${pool.soft_rpm_per_user} запр./мин на аккаунт`}`
                : ` · окно ${windowName(pool.window_kind)} · буфер ${pool.safe_buffer_pct}%`}
            </p>
          </div>
          <Show
            when={!free}
            fallback={
              <span class="owner-badge owner-badge-free">
                Бесплатный резерв
              </span>
            }
          >
            <Show when={live() && pool.capacity}>
              {(cap) => (
                <span class={overcommitBadgeClass(cap().overcommit_state)}>
                  Овербукинг{' '}
                  {cap().effective_cap === 0 && cap().allocated > 0
                    ? 'без ёмкости'
                    : `${cap().overcommit_pct}%`}{' '}
                  (цель ≤{pool.target_overcommit_pct}%)
                </span>
              )}
            </Show>
          </Show>
        </div>
        <Show
          when={!free}
          fallback={
            <p class="owner-note">
              В режиме «По приоритету» первым пробуется доступный источник с
              меньшим числом. При равных значениях сохраняется порядок сервера.
            </p>
          }
        >
          <p class="owner-note">
            <Show when={live() && pool.capacity} fallback="Остаток неизвестен">
              {(cap) => (
                <>
                  Остаток:{' '}
                  <code>{formatPoolAmount(pool.unit, cap().remaining)}</code> из{' '}
                  <code>
                    {formatPoolAmount(pool.unit, cap().effective_cap)}
                  </code>
                </>
              )}
            </Show>
            {' · '}
            {pool.fallback_pool_id
              ? 'бесплатный резерв настроен'
              : 'бесплатный резерв не настроен'}
          </p>
        </Show>
        <div class="owner-row-actions">
          <Button
            type="button"
            size="sm"
            variant="secondary"
            aria-label={`Настроить пул ${pool.name}`}
            onClick={(e) => openEditor({ kind: 'pool', pool }, e.currentTarget)}
          >
            Настроить пул
          </Button>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            aria-label={`Добавить источник в ${pool.name}`}
            onClick={(e) =>
              openEditor({ kind: 'source', pool }, e.currentTarget)
            }
          >
            Добавить источник
          </Button>
        </div>
        <Show
          when={sources().length}
          fallback={
            <OwnerEmpty
              label={`В пуле «${pool.name}» пока нет источников. Добавьте источник, уже настроенный в шлюзе.`}
            />
          }
        >
          <div
            class="owner-table-scroll"
            role="region"
            aria-label={`Источники пула ${pool.name}`}
            tabIndex={0}
          >
            <table class="owner-table">
              <thead>
                <tr>
                  <th scope="col">Источник</th>
                  <th scope="col">Модели</th>
                  <th scope="col">Приоритет</th>
                  <th scope="col">Статус</th>
                  <th scope="col">Действия</th>
                </tr>
              </thead>
              <tbody>
                <For each={sources()}>
                  {(source) => (
                    <tr>
                      <th scope="row">
                        {source.display_name}
                        <div class="owner-note">
                          {source.route_provider ? (
                            <>
                              Маршрут: <code>{source.route_provider}</code>
                            </>
                          ) : (
                            'Маршрут не привязан'
                          )}
                        </div>
                        <Show when={pool.unit === 'usd'}>
                          <div class="owner-note">
                            Потолки: 24 ч —{' '}
                            {formatWindowCap(source.daily_cap_usd)}, 30 дн —{' '}
                            {formatWindowCap(source.monthly_cap_usd)}
                          </div>
                          <Show
                            when={
                              live() &&
                              source.telemetry_live &&
                              (source.live_daily_cap_usd != null ||
                                source.live_monthly_cap_usd != null)
                            }
                          >
                            <div class="owner-note">
                              В шлюзе: 24 ч —{' '}
                              {formatWindowCap(source.live_daily_cap_usd)}, 30
                              дн —{' '}
                              {formatWindowCap(source.live_monthly_cap_usd)}
                            </div>
                          </Show>
                        </Show>
                      </th>
                      <td>
                        <code>{source.models.join(', ') || '—'}</code>
                      </td>
                      <td>
                        <code>{source.priority}</code>
                      </td>
                      <td>
                        {source.route_provider
                          ? live() && source.telemetry_live
                            ? SOURCE_STATUS[source.status]
                            : 'Настроен · состояние неизвестно'
                          : 'Не привязан'}
                        <Show
                          when={
                            !free &&
                            live() &&
                            source.telemetry_live &&
                            source.used_in_window !== undefined
                          }
                        >
                          <div class="owner-note">
                            Расход{' '}
                            {formatPoolAmount(
                              pool.unit,
                              source.used_in_window!
                            )}{' '}
                            /{' '}
                            {source.observed_cap_amount != null ||
                            source.live_hard_cap_amount != null
                              ? formatPoolAmount(
                                  pool.unit,
                                  (source.observed_cap_amount ??
                                    source.live_hard_cap_amount)!
                                )
                              : '—'}
                          </div>
                        </Show>
                      </td>
                      <td>
                        <div class="owner-row-actions owner-actions-inline">
                          <Button
                            type="button"
                            size="sm"
                            variant="secondary"
                            aria-label={`Изменить источник ${source.display_name}`}
                            onClick={(e) =>
                              openEditor(
                                { kind: 'source', pool, source },
                                e.currentTarget
                              )
                            }
                          >
                            Изменить
                          </Button>
                          <Button
                            type="button"
                            size="sm"
                            variant="secondary"
                            aria-label={`${source.status === 'paused' ? 'Включить' : 'Приостановить'} источник ${source.display_name}`}
                            onClick={(e) => {
                              const paused = source.status === 'paused';
                              openEditor(
                                {
                                  kind: 'command',
                                  draft: sourceCommand(
                                    paused
                                      ? `Включить «${source.display_name}»`
                                      : `Приостановить «${source.display_name}»`,
                                    {
                                      action: 'set_source_status',
                                      source_id: source.source_id,
                                      status: paused ? 'healthy' : 'paused',
                                    },
                                    'incident_response'
                                  ),
                                },
                                e.currentTarget
                              );
                            }}
                          >
                            {source.status === 'paused' ? 'Включить' : 'Пауза'}
                          </Button>
                          <Show
                            when={
                              source.source_kind === 'subscription' &&
                              source.status !== 'paused'
                            }
                          >
                            <Button
                              type="button"
                              size="sm"
                              variant="secondary"
                              title="Ручная пауза на 45 минут; не меняет наблюдаемую ёмкость"
                              onClick={(e) => {
                                const cooling = source.status === 'cooldown';
                                openEditor(
                                  {
                                    kind: 'command',
                                    draft: sourceCommand(
                                      cooling
                                        ? `Снять паузу «${source.display_name}»`
                                        : `Поставить «${source.display_name}» на паузу на 45 минут`,
                                      {
                                        action: 'set_source_status',
                                        source_id: source.source_id,
                                        status: cooling
                                          ? 'healthy'
                                          : 'cooldown',
                                        ...(!cooling
                                          ? { cooldown_minutes: 45 }
                                          : {}),
                                      },
                                      'incident_response'
                                    ),
                                  },
                                  e.currentTarget
                                );
                              }}
                            >
                              {source.status === 'cooldown'
                                ? 'Снять паузу'
                                : 'Пауза на 45 минут'}
                            </Button>
                          </Show>
                        </div>
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </div>
        </Show>
      </article>
    );
  };

  return (
    <section aria-label="Источники и пулы" class="owner-section owner-stack">
      <h2>Источники и пулы</h2>
      <p class="owner-note">
        Пул делит ёмкость между людьми, источник её даёт. Здесь меняется только
        каталог Rox. Ключи и подписки подключают в самом шлюзе, эта страница их
        не видит и не принимает.
      </p>
      <ol class="owner-steps" aria-label="Как подключить ёмкость">
        <li>
          <strong>1. Подключение в шлюзе</strong>
          <span>Ключ или подписку добавляют в шлюзе Rox, вне этой панели</span>
        </li>
        <li>
          <strong>2. Пул</strong>
          <span>Задайте окно, буфер и бесплатный резерв</span>
        </li>
        <li>
          <strong>3. Источник</strong>
          <span>Добавьте в пул и укажите имя маршрута из шлюза</span>
        </li>
        <li>
          <strong>4. Лимиты</strong>
          <span>Раздайте ёмкость тарифам и людям в разделе лимитов</span>
        </li>
      </ol>
      <Show
        when={!dashboard.loading() || dashboard.data()}
        fallback={<OwnerLoading label="Загружаю пулы и источники…" />}
      >
        <Show
          when={!dashboard.error()}
          fallback={
            <OwnerErrorView
              error={dashboard.error()!}
              onRetry={dashboard.refetch}
            />
          }
        >
          <Show when={dashboard.data()}>
            {(data) => (
              <>
                <div class="owner-row-actions">
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    onClick={(e) =>
                      openEditor({ kind: 'pool' }, e.currentTarget)
                    }
                  >
                    Создать пул
                  </Button>
                </div>
                <Show when={pools().length > 0}>
                  <PoolsSummary
                    pools={pools()}
                    live={data().telemetry_state === 'live'}
                    onOpen={(pool, trigger) =>
                      openEditor({ kind: 'pool', pool }, trigger)
                    }
                  />
                </Show>
                <Show when={created()}>
                  {(what) => (
                    <div role="status" class="owner-status">
                      {what()}. Применено и записано в журнал.
                    </div>
                  )}
                </Show>
                <Show when={editor()} keyed>
                  {(selection) => (
                    <section
                      class="owner-card"
                      aria-label="Редактор источников и пулов"
                      tabIndex={-1}
                      ref={editorRegion}
                      onKeyDown={(e) => {
                        if (e.key === 'Escape' && e.target === e.currentTarget)
                          closeEditor();
                      }}
                    >
                      <div class="owner-row-actions owner-actions-inline">
                        <Button
                          type="button"
                          size="sm"
                          variant="secondary"
                          onClick={closeEditor}
                        >
                          Закрыть редактор
                        </Button>
                      </div>
                      {selection.kind === 'pool' ? (
                        <PoolForm
                          keyPool={selection.pool}
                          pools={pools()}
                          freePoolId={data().free_fallback_pool_id}
                          onApplied={
                            selection.pool ? applied : appliedNew('Пул создан')
                          }
                        />
                      ) : selection.kind === 'source' ? (
                        <SourceForm
                          pool={selection.pool}
                          source={selection.source}
                          onApplied={
                            selection.source
                              ? applied
                              : appliedNew('Источник добавлен')
                          }
                        />
                      ) : (
                        <CommandRunner
                          draft={() => selection.draft}
                          onApplied={applied}
                        />
                      )}
                    </section>
                  )}
                </Show>
                <Show
                  when={freePool()}
                  keyed
                  fallback={
                    <OwnerEmpty label="Бесплатный резерв не настроен. Создайте выделенный пул бесплатных моделей." />
                  }
                >
                  {renderPool}
                </Show>
                <Show
                  when={primary().length}
                  fallback={
                    <OwnerEmpty
                      label={
                        props.search.trim()
                          ? 'Нет основных пулов или моделей по вашему запросу.'
                          : 'Основных пулов пока нет. Создайте пул для API или подписки.'
                      }
                    />
                  }
                >
                  <For each={primary()}>{renderPool}</For>
                </Show>
              </>
            )}
          </Show>
        </Show>
      </Show>
    </section>
  );
}

function SourceForm(props: {
  pool: SupplyPoolRow;
  source?: UpstreamSourceRow;
  onApplied: () => void;
}) {
  const options = PROVIDERS.filter((opt) => opt[2] === props.pool.pool_kind);
  const [provider, setProvider] = createSignal(
    props.source?.provider ?? options[0]?.[0] ?? ''
  );
  const [sourceId, setSourceId] = createSignal(
    props.source?.route_provider ? props.source.source_id : ''
  );
  const [routeProvider, setRouteProvider] = createSignal(
    props.source?.route_provider ?? ''
  );
  const [zeroTariff, setZeroTariff] = createSignal(
    props.source?.zero_provider_tariff ?? false
  );
  const [maxSpend, setMaxSpend] = createSignal(
    String(props.source?.max_request_micro_usd ?? '')
  );
  const usdPool = props.pool.unit === 'usd';
  const [dailyCap, setDailyCap] = createSignal(
    String(props.source?.daily_cap_usd ?? '')
  );
  const [monthlyCap, setMonthlyCap] = createSignal(
    String(props.source?.monthly_cap_usd ?? '')
  );
  const [name, setName] = createSignal(props.source?.display_name ?? '');
  const [modelsText, setModels] = createSignal(
    props.source?.models.join(', ') ?? ''
  );
  const [cap, setCap] = createSignal(
    props.source ? String(props.source.hard_cap_amount) : ''
  );
  const [rpm, setRpm] = createSignal(String(props.source?.hard_cap_rpm ?? ''));
  const [concurrency, setConcurrency] = createSignal(
    String(props.source?.max_concurrency ?? 2)
  );
  const [priority, setPriority] = createSignal(
    String(props.source?.priority ?? 100)
  );
  const models = createMemo(() => [
    ...new Set(
      modelsText()
        .split(/[,\n]/)
        .map((model) => model.trim())
        .filter(Boolean)
    ),
  ]);
  const errors = createMemo(() => {
    const title = name().trim();
    if (!title) return 'Введите название источника.';
    const route = routeProvider().trim();
    const id = props.source?.source_id ?? sourceId().trim().toLowerCase();
    if (
      (route || id) &&
      (!UUID.test(id) || id === '00000000-0000-0000-0000-000000000000')
    )
      return 'Укажите UUID подключения в шлюзе.';
    if (
      !props.source &&
      id &&
      props.pool.sources.some((source) => source.source_id === id)
    )
      return 'Это подключение уже добавлено; измените существующий источник.';
    // Without an id the server derives it from the name and would overwrite.
    if (
      !props.source &&
      !id &&
      props.pool.sources.some((source) => source.display_name === title)
    )
      return 'Источник с таким названием уже есть в пуле; выберите другое название или измените существующий.';
    if (route && !/^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/.test(route))
      return 'Имя маршрута: до 128 латинских букв, цифр, точек, дефисов или подчёркиваний. Первой поставьте букву или цифру.';
    if (!props.source && id && !route)
      return 'Для привязки подключения укажите точное имя маршрута.';
    if (props.pool.pool_kind === 'free_upstream' && route && !zeroTariff())
      return 'Для бесплатного резерва подтвердите нулевой тариф провайдера.';
    if (
      props.pool.unit === 'usd' &&
      (route || maxSpend().trim()) &&
      !integerIn(maxSpend(), 1, Number.MAX_SAFE_INTEGER)
    )
      return 'Для платного маршрута укажите положительный целый предел на запрос в микро-USD.';
    if (!props.source && !options.some((opt) => opt[0] === provider()))
      return 'Выберите провайдера подходящего типа.';
    const capAmount = Number(cap());
    if (!cap().trim() || !Number.isFinite(capAmount) || capAmount < 0)
      return 'Ёмкость должна быть числом не меньше нуля.';
    if (
      route &&
      props.pool.unit === 'usd' &&
      Number(maxSpend()) > Math.round(capAmount * 1_000_000)
    )
      return 'Предел одного запроса превышает денежный лимит источника.';
    if (usdPool) {
      for (const [raw, window] of [
        [dailyCap(), '24 ч'],
        [monthlyCap(), '30 дн'],
      ] as const) {
        if (!raw.trim()) continue;
        const usd = Number(raw);
        if (!validWindowCapUsd(usd))
          return `Потолок за ${window} — положительная сумма в USD, не точнее $0.000001.`;
        if (route && Number(maxSpend()) > Math.round(usd * 1_000_000))
          return `Предел одного запроса превышает потолок за ${window}.`;
      }
    }
    if (route && props.pool.unit === 'rpm' && !Number.isSafeInteger(capAmount))
      return 'Укажите целое число запросов в окне пула.';
    if (!integerIn(concurrency(), 1, 200))
      return 'Макс. параллельность — целое число от 1 до 200.';
    if (rpm().trim() && !integerIn(rpm(), 1, 1_000_000))
      return 'Предел запросов в минуту — целое число от 1 до 1 000 000.';
    if (!integerIn(priority(), 0, 1_000_000))
      return 'Приоритет — целое число от 0 до 1 000 000.';
    if (!models().length) return 'Укажите хотя бы один идентификатор модели.';
    if (
      props.source?.provider === 'openrouter_free' &&
      models().some(
        (model) => !model.endsWith(':free') && model !== 'openrouter/free'
      )
    )
      return 'В ранее настроенном резерве нельзя использовать платные модели.';
    return undefined;
  });
  const draft = createMemo(
    (): CommandDraft => ({
      ...sourceCommand(
        `${props.source ? 'Сохранить' : 'Добавить'} источник «${name().trim() || 'без названия'}»`,
        {
          action: 'upsert_source',
          source_id:
            props.source?.source_id ??
            (sourceId().trim().toLowerCase() || undefined),
          pool_id: props.pool.pool_id,
          ...(routeProvider().trim()
            ? { route_provider: routeProvider().trim() }
            : {}),
          ...(props.pool.pool_kind === 'free_upstream'
            ? { zero_provider_tariff: zeroTariff() }
            : {}),
          ...(props.pool.unit === 'usd' && maxSpend().trim()
            ? { max_request_micro_usd: Number(maxSpend()) }
            : {}),
          // Window ceilings exist only on USD pools; Auth rejects them elsewhere.
          ...(usdPool
            ? {
                ...windowCapPatch(
                  'daily_cap_usd',
                  dailyCap(),
                  props.source?.daily_cap_usd
                ),
                ...windowCapPatch(
                  'monthly_cap_usd',
                  monthlyCap(),
                  props.source?.monthly_cap_usd
                ),
              }
            : {}),
          provider: provider(),
          source_kind: props.pool.pool_kind,
          display_name: name().trim(),
          models: models(),
          hard_cap_amount: Number(cap()),
          hard_cap_rpm: rpm().trim() ? Number(rpm()) : null,
          max_concurrency: Number(concurrency()),
          priority: Number(priority()),
        }
      ),
      supported: !errors(),
      unsupportedReason: errors(),
    })
  );
  return (
    <>
      <h3>
        {props.source
          ? `Изменить «${props.source.display_name}»`
          : `Добавить источник в «${props.pool.name}»`}
      </h3>
      <div class="owner-form owner-form-grid">
        <label>
          Провайдер источника
          <select
            value={provider()}
            onChange={(e) => setProvider(e.currentTarget.value)}
            disabled={!!props.source}
          >
            <For each={options}>
              {([id, label]) => <option value={id}>{label}</option>}
            </For>
            <Show
              when={props.source && !options.some(([id]) => id === provider())}
            >
              <option value={provider()}>{provider()}</option>
            </Show>
          </select>
        </label>
        <label>
          UUID подключения в шлюзе
          <input
            aria-label="UUID подключения в шлюзе"
            aria-describedby="owner-source-id-help"
            value={props.source?.source_id ?? sourceId()}
            readOnly={!!props.source}
            onInput={(e) => setSourceId(e.currentTarget.value)}
          />
          <small id="owner-source-id-help">
            При добавлении пустые UUID и имя маршрута оставляют запись без
            привязки. Секрет сюда не вводится.
          </small>
        </label>
        <label>
          Имя маршрута в шлюзе
          <input
            aria-label="Имя маршрута в шлюзе"
            aria-describedby="owner-source-route-help"
            value={routeProvider()}
            readOnly={!!props.source?.route_provider}
            onInput={(e) => setRouteProvider(e.currentTarget.value)}
          />
          <small id="owner-source-route-help">
            Точное имя готового подключения в шлюзе Rox, не название модели и не
            адрес <code>api.rox.one</code>.
          </small>
        </label>
        <Show when={props.pool.unit === 'usd'}>
          <label>
            Максимум на запрос в микро-USD
            <input
              aria-label="Максимум на запрос в микро-USD"
              aria-describedby="owner-source-spend-help"
              type="number"
              min="1"
              max={Number.MAX_SAFE_INTEGER}
              value={maxSpend()}
              onInput={(e) => setMaxSpend(e.currentTarget.value)}
            />
            <small id="owner-source-spend-help">
              Например, 25 000 микро-USD = $0,025.
            </small>
          </label>
          <label>
            Потолок расхода за 24 часа, USD
            <input
              aria-label="Потолок расхода источника за 24 часа, USD"
              aria-describedby="owner-source-window-help"
              type="number"
              min="0.000001"
              step="any"
              value={dailyCap()}
              onInput={(e) => setDailyCap(e.currentTarget.value)}
              placeholder="Не задан"
            />
          </label>
          <label>
            Потолок расхода за 30 дней, USD
            <input
              aria-label="Потолок расхода источника за 30 дней, USD"
              aria-describedby="owner-source-window-help"
              type="number"
              min="0.000001"
              step="any"
              value={monthlyCap()}
              onInput={(e) => setMonthlyCap(e.currentTarget.value)}
              placeholder="Не задан"
            />
          </label>
          <small id="owner-source-window-help">
            Необязательные жёсткие потолки трат этого источника в скользящих
            окнах: 24 часа и 30 дней считаются раздельно, независимо от окна
            пула. Пустое поле снимает потолок.
          </small>
        </Show>
        <Show when={props.pool.pool_kind === 'free_upstream'}>
          <label class="owner-inline-check">
            <input
              type="checkbox"
              checked={zeroTariff()}
              onChange={(e) => setZeroTariff(e.currentTarget.checked)}
            />
            Провайдер тарифицирует запросы по нулевой ставке
          </label>
        </Show>
        <label>
          Название источника
          <input
            value={name()}
            onInput={(e) => setName(e.currentTarget.value)}
          />
        </label>
        <label>
          Модели источника
          <input
            value={modelsText()}
            onInput={(e) => setModels(e.currentTarget.value)}
            placeholder="Идентификаторы через запятую"
          />
        </label>
        <label>
          Жёсткий предел источника
          <input
            aria-label="Хардкап источника"
            aria-describedby="owner-source-cap-help"
            type="number"
            min="0"
            step="any"
            value={cap()}
            onInput={(e) => setCap(e.currentTarget.value)}
          />
          <small id="owner-source-cap-help">
            Единица пула: {props.pool.unit.toUpperCase()}
          </small>
        </label>
        <label>
          Макс. параллельность
          <input
            type="number"
            min="1"
            max="200"
            value={concurrency()}
            onInput={(e) => setConcurrency(e.currentTarget.value)}
          />
        </label>
        <label>
          Предел запросов в минуту
          <input
            type="number"
            min="1"
            max="1000000"
            value={rpm()}
            onInput={(e) => setRpm(e.currentTarget.value)}
            placeholder="Не задан"
          />
        </label>
        <label>
          Приоритет источника
          <input
            aria-label="Приоритет источника"
            aria-describedby="owner-source-priority-help"
            type="number"
            min="0"
            max="1000000"
            value={priority()}
            onInput={(e) => setPriority(e.currentTarget.value)}
          />
          <small id="owner-source-priority-help">
            Меньшее число проверяется первым.
          </small>
        </label>
      </div>
      <CommandRunner draft={draft} onApplied={props.onApplied} />
    </>
  );
}

function PoolForm(props: {
  keyPool?: SupplyPoolRow;
  pools: SupplyPoolRow[];
  freePoolId: string;
  onApplied: () => void;
}) {
  const existing = props.keyPool;
  const [kind, setKind] = createSignal<SupplyPoolRow['pool_kind']>(
    existing?.pool_kind ?? 'api_key'
  );
  const [id, setId] = createSignal(existing?.pool_id ?? '');
  const [name, setName] = createSignal(existing?.name ?? '');
  const [windowKind, setWindow] = createSignal(existing?.window_kind ?? '30d');
  const [routing, setRouting] = createSignal(
    existing?.routing_strategy ?? 'least_used'
  );
  const [buffer, setBuffer] = createSignal(
    String(existing?.safe_buffer_pct ?? 0)
  );
  const [target, setTarget] = createSignal(
    String(existing?.target_overcommit_pct ?? 100)
  );
  const [fallback, setFallback] = createSignal(
    existing?.fallback_pool_id ?? ''
  );
  const [userQuota, setUserQuota] = createSignal(
    existing?.fallback_on_user_quota ?? true
  );
  const [poolQuota, setPoolQuota] = createSignal(
    existing?.fallback_on_pool_exhausted ?? true
  );
  const [tooMany, setTooMany] = createSignal(existing?.fallback_on_429 ?? true);
  const [rpm, setRpm] = createSignal(String(existing?.soft_rpm_per_user ?? ''));
  const [enabled, setEnabled] = createSignal(existing?.enabled ?? true);
  const isFree = () =>
    existing
      ? existing.pool_role === 'fallback_free'
      : kind() === 'free_upstream';
  const poolId = () => (isFree() && !existing ? props.freePoolId : id().trim());
  const errors = createMemo(() => {
    if (!name().trim()) return 'Введите название пула.';
    if (!/^[a-z0-9_-]+$/.test(poolId()) && !existing)
      return 'Идентификатор: строчные латинские буквы, цифры, дефис или подчёркивание.';
    if (
      !existing &&
      (props.pools.some((p) => p.pool_id === poolId()) ||
        (!isFree() && poolId() === props.freePoolId))
    )
      return 'Этот идентификатор уже занят или зарезервирован.';
    if (!integerIn(buffer(), 0, 50)) return 'Буфер — целое число от 0 до 50%.';
    if (!integerIn(target(), 100, 500))
      return 'Цель овербукинга — целое число от 100 до 500%.';
    if (rpm().trim() && !integerIn(rpm(), 1, MAX_I32))
      return 'Предел запросов в минуту — положительное целое число.';
    return undefined;
  });
  const draft = createMemo((): CommandDraft => {
    const free = isFree();
    return {
      ...sourceCommand(
        `${existing ? 'Сохранить' : 'Создать'} пул «${name().trim() || 'без названия'}»`,
        {
          action: 'upsert_pool',
          pool_id: poolId(),
          name: name().trim(),
          pool_role: free ? 'fallback_free' : 'primary',
          pool_kind: kind(),
          unit:
            existing?.unit ??
            (free ? 'rpm' : kind() === 'subscription' ? 'ru' : 'usd'),
          window_kind: windowKind(),
          routing_strategy: routing(),
          safe_buffer_pct: Number(buffer()),
          target_overcommit_pct: Number(target()),
          fallback_pool_id: free ? null : fallback() || null,
          fallback_on_user_quota: !free && userQuota(),
          fallback_on_pool_exhausted: !free && poolQuota(),
          fallback_on_429: !free && tooMany(),
          soft_rpm_per_user: rpm().trim() ? Number(rpm()) : null,
          enabled: enabled(),
        }
      ),
      supported: !errors(),
      unsupportedReason: errors(),
    };
  });
  return (
    <>
      <h3>{existing ? `Настройки «${existing.name}»` : 'Новый пул'}</h3>
      <Show when={existing}>
        <p class="owner-note">
          Тип, единица и окно действующего пула неизменны. Для другой ёмкости
          или окна создайте новый пул.
        </p>
      </Show>
      <div class="owner-form owner-form-grid">
        <label>
          Тип пула
          <select
            disabled={!!existing}
            value={kind()}
            onChange={(e) => {
              const next = e.currentTarget.value as SupplyPoolRow['pool_kind'];
              setKind(next);
              setRouting(
                next === 'free_upstream' ? 'priority_order' : 'least_used'
              );
              setWindow(
                next === 'free_upstream'
                  ? 'unlimited'
                  : next === 'subscription'
                    ? '5h'
                    : '30d'
              );
            }}
          >
            <option value="api_key">Платный API</option>
            <option value="subscription">Подписка</option>
            <option
              value="free_upstream"
              disabled={
                !existing &&
                props.pools.some((p) => p.pool_id === props.freePoolId)
              }
            >
              Бесплатный резерв
            </option>
          </select>
        </label>
        <label>
          Идентификатор пула
          <input
            value={poolId()}
            readOnly={!!existing || isFree()}
            onInput={(e) => setId(e.currentTarget.value)}
          />
        </label>
        <label>
          Название пула
          <input
            value={name()}
            onInput={(e) => setName(e.currentTarget.value)}
          />
        </label>
        <label>
          Окно
          <select
            disabled={!!existing}
            value={windowKind()}
            onChange={(e) =>
              setWindow(e.currentTarget.value as SupplyPoolRow['window_kind'])
            }
          >
            <For each={WINDOWS}>
              {(value) => (
                <option value={value}>
                  {value === 'unlimited' ? 'Без окна' : windowName(value)}
                </option>
              )}
            </For>
          </select>
        </label>
        <label>
          Маршрутизация
          <select
            value={routing()}
            onChange={(e) => setRouting(e.currentTarget.value)}
          >
            <For each={ROUTING}>
              {([value, label]) => <option value={value}>{label}</option>}
            </For>
          </select>
        </label>
        <label>
          Буфер (%)
          <input
            type="number"
            min="0"
            max="50"
            value={buffer()}
            onInput={(e) => setBuffer(e.currentTarget.value)}
          />
          <small>Доля ёмкости, не доступная для распределения.</small>
        </label>
        <label>
          Цель овербукинга (%)
          <input
            type="number"
            min="100"
            max="500"
            value={target()}
            onInput={(e) => setTarget(e.currentTarget.value)}
          />
        </label>
        <label>
          Запросов в минуту на аккаунт
          <input
            type="number"
            min="1"
            max={MAX_I32}
            value={rpm()}
            onInput={(e) => setRpm(e.currentTarget.value)}
            placeholder="Не задано"
          />
        </label>
        <label class="owner-inline-check">
          <input
            type="checkbox"
            checked={enabled()}
            onChange={(e) => setEnabled(e.currentTarget.checked)}
          />
          Пул включён
        </label>
        <Show when={!isFree()}>
          <label>
            Бесплатный резерв
            <select
              value={fallback()}
              onChange={(e) => setFallback(e.currentTarget.value)}
            >
              <option value="">Не использовать</option>
              <For
                each={props.pools.filter(
                  (p) => p.pool_role === 'fallback_free'
                )}
              >
                {(p) => <option value={p.pool_id}>{p.name}</option>}
              </For>
            </select>
          </label>
          <Show when={fallback()}>
            <fieldset class="owner-fieldset">
              <legend>Когда переходить на резерв</legend>
              <label class="owner-inline-check">
                <input
                  type="checkbox"
                  checked={userQuota()}
                  onChange={(e) => setUserQuota(e.currentTarget.checked)}
                />
                Личный лимит исчерпан
              </label>
              <label class="owner-inline-check">
                <input
                  type="checkbox"
                  checked={poolQuota()}
                  onChange={(e) => setPoolQuota(e.currentTarget.checked)}
                />
                Пул исчерпан
              </label>
              <label class="owner-inline-check">
                <input
                  type="checkbox"
                  checked={tooMany()}
                  onChange={(e) => setTooMany(e.currentTarget.checked)}
                />
                Источник вернул 429
              </label>
            </fieldset>
          </Show>
        </Show>
      </div>
      <CommandRunner draft={draft} onApplied={props.onApplied} />
    </>
  );
}
