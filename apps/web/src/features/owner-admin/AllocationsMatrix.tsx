import { Button } from '@ui/components/Button';
import { createMemo, createSignal, For, type JSX, Show } from 'solid-js';
import type {
  AccountAllocationRow,
  AccountPoolAllocationItem,
  AllocationsMatrixResponse,
  OwnerReason,
} from './client';
import { accountStatusName, planName, windowName } from './labels';
import {
  type CommandDraft,
  CommandRunner,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { formatPoolAmount, overcommitBadgeClass } from './SupplyPools';

const PAGE_LIMIT = 50;
/** Plans an account can be on. A preset for any other name reaches nobody. */
const PRESET_TIERS = ['free', 'rox_pilot', 'premium', 'business', 'max'];
const isPresetTier = (tier: string) => PRESET_TIERS.includes(tier);
export type MatrixPool = AllocationsMatrixResponse['pools'][number];
type AllocationPreset = AllocationsMatrixResponse['presets'][number];
type AllocationIntent =
  | { view: 'pool'; id: string }
  | { view: 'account'; id: string };

function commitment(amount: number, capacity: number, target: number) {
  const pct =
    capacity > 0
      ? Math.round((100 * amount) / capacity)
      : amount > 0
        ? null
        : 0;
  return {
    text: pct === null ? 'нет ёмкости' : `${pct}%`,
    state:
      pct === null || pct > target
        ? 'over_target'
        : pct > 100
          ? 'pooled_ok'
          : 'guaranteed',
  };
}

function parseLimit(raw: string) {
  const amount = Number(raw);
  return raw.trim() && Number.isFinite(amount) && amount >= 0
    ? amount
    : undefined;
}

function effectiveMode(item: AccountPoolAllocationItem) {
  if (item.effective_mode) return item.effective_mode;
  return item.mode === 'inherit_preset' ? undefined : item.mode;
}

/**
 * What the limit field starts from. Nothing assigned and nothing inherited
 * leaves it empty: a 0 there would read as a limit someone set.
 */
function startingAmount(item: AccountPoolAllocationItem | undefined): string {
  if (!item || item.effective_source === 'none') return '';
  if (item.effective_source === 'preset') {
    return String(item.effective_limit ?? '');
  }
  return item.has_override_row === false ? '' : String(item.limit_amount);
}

const hasOwnLimit = (item: AccountPoolAllocationItem | undefined) =>
  !!item && item.has_override_row !== false && item.mode !== 'inherit_preset';

/** Whether the person has a limit of their own, and what stands there. */
function describeOwn(item: AccountPoolAllocationItem | undefined): string {
  if (!item) return 'Лимит не назначен';
  if (item.has_override_row === false || item.mode === 'inherit_preset') {
    return item.effective_source === 'preset'
      ? 'Личного лимита нет, действует лимит тарифа'
      : 'Личного лимита нет, и тариф его не задаёт';
  }
  if (item.mode === 'pooled_cap' && item.limit_amount === 0) {
    return 'Личный лимит 0: платные модели пула закрыты';
  }
  return MODE[item.mode];
}

/** The limit the gateway receives, with where it comes from. */
function describeEffective(
  item: AccountPoolAllocationItem | undefined,
  pool: MatrixPool,
  tier: string | null | undefined
) {
  const mode = item && effectiveMode(item);
  if (!item || !mode) return 'Действующий лимит неизвестен';
  if (mode === 'blocked') {
    return item.effective_source === 'none'
      ? 'Нет квоты: для тарифа нет шаблона'
      : 'Заблокирован';
  }
  const limit = item.effective_limit ?? item.limit_amount;
  const amount = formatPoolAmount(pool.unit, limit);
  if (mode === 'percent_of_pool') {
    return `Доля пула ${item.share_pct ?? 0}% ≈ ${amount} от настроенной ёмкости`;
  }
  if (item.effective_source === 'preset') {
    return tier
      ? `По тарифу ${planName(tier)}: ${amount}`
      : `По тарифу: ${amount}`;
  }
  return `Фиксированный: ${amount}`;
}

const planLabel = (tier: string | null | undefined) =>
  tier ? planName(tier) : 'тариф не указан';

function displayAccount(account: AccountAllocationRow) {
  return account.handle ? `@${account.handle}` : account.account_id;
}

export function AllocationsMatrix(props: {
  search: string;
  initial?: AllocationIntent;
}) {
  const owner = useOwnerAdmin();
  const [view, setView] = createSignal<'pool' | 'account' | 'presets'>(
    props.initial?.view ?? 'pool'
  );
  const [poolId, setPoolId] = createSignal(
    props.initial?.view === 'pool' ? props.initial.id : ''
  );
  const [accountId, setAccountId] = createSignal(
    props.initial?.view === 'account' ? props.initial.id : ''
  );
  const [pending, setPending] = createSignal<CommandDraft>();
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');
  const [targetSearch, setTargetSearch] = createSignal(
    props.initial?.view === 'account' ? props.initial.id : ''
  );
  const search = () => props.search.trim().replace(/^@/, '') || targetSearch();
  // Cursors of the pages opened so far, kept with the search they belong to:
  // another search starts from its first page.
  const [trail, setTrail] = createSignal<{ search: string; after: string[] }>({
    search: search(),
    after: [],
  });
  const cursors = () => (trail().search === search() ? trail().after : []);
  const after = () => cursors().at(-1);
  const matrix = useOwnerQuery<AllocationsMatrixResponse>(
    () => `allocations:matrix:${search()}:${after() ?? ''}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'allocations', {
          view: 'matrix',
          ...(search() ? { search: search() } : {}),
          ...(after() ? { after: after() } : {}),
          limit: PAGE_LIMIT,
        })
        .then((data) => data as AllocationsMatrixResponse)
  );
  const usageLive = () => matrix.data()?.usage_state === 'live';
  const openPage = (next: string[]) => {
    resetLocal();
    setTrail({ search: search(), after: next });
  };
  const pools = createMemo(() => matrix.data()?.pools ?? []);
  const accounts = createMemo(() => matrix.data()?.accounts ?? []);
  const activePool = createMemo(
    () => pools().find((p) => p.pool_id === poolId()) ?? pools()[0]
  );
  const activeAccount = createMemo(
    () => accounts().find((a) => a.account_id === accountId()) ?? accounts()[0]
  );
  const [draft, setDraft] = createSignal<{
    poolId: string;
    accountId: string;
    value: string;
  }>();
  const projected = createMemo(() => {
    const pool = activePool();
    const change = draft();
    if (!pool || change?.poolId !== pool.pool_id) return undefined;
    const amount = parseLimit(change.value);
    const account = accounts().find((a) => a.account_id === change.accountId);
    if (amount === undefined || !account) return undefined;
    const current = account.allocations.find((a) => a.pool_id === pool.pool_id);
    const previous =
      current && current.mode !== 'blocked' ? current.limit_amount : 0;
    return commitment(
      Math.max(0, pool.capacity.allocated - previous + amount),
      pool.capacity.effective_cap,
      pool.target_overcommit_pct
    );
  });
  let commandRegion!: HTMLElement;
  let returnFocus: HTMLElement | undefined;
  const queue = (
    label: string,
    input: Record<string, unknown>,
    trigger: HTMLElement
  ) => {
    returnFocus = trigger;
    setPending({
      label,
      supported: true,
      command: {
        command_id: '',
        reason: reason(),
        action: { kind: 'change', domain: 'allocations', input },
      },
    });
    commandRegion.focus();
  };
  const resetLocal = () => {
    setDraft(undefined);
    setPending(undefined);
  };

  function AllocationRow(row: {
    pool: MatrixPool;
    account: AccountAllocationRow;
    heading: string;
    showPool?: boolean;
  }) {
    const allocation = () =>
      row.account.allocations.find((a) => a.pool_id === row.pool.pool_id);
    const [amountText, setAmountText] = createSignal(
      startingAmount(allocation())
    );
    const target = {
      account_id: row.account.account_id,
      pool_id: row.pool.pool_id,
    };
    const boost = row.pool.unit === 'usd' ? 5 : 10;
    const accountName = displayAccount(row.account);
    return (
      <tr>
        <th scope="row">
          {row.heading}
          <div class="owner-note">
            {row.showPool
              ? `Окно ${windowName(row.pool.window_kind)} · овербукинг пула ${commitment(row.pool.capacity.allocated, row.pool.capacity.effective_cap, row.pool.target_overcommit_pct).text}`
              : planLabel(row.account.plan_tier)}
          </div>
        </th>
        <td>
          <div class="owner-row-actions owner-actions-inline">
            <input
              class="owner-limit-input"
              aria-label={`Лимит ${row.showPool ? row.pool.name : (row.account.handle ?? row.account.account_id)}`}
              type="number"
              min="0"
              step="any"
              placeholder="не задан"
              value={amountText()}
              onInput={(e) => {
                const value = e.currentTarget.value;
                setAmountText(value);
                setDraft({
                  poolId: target.pool_id,
                  accountId: target.account_id,
                  value,
                });
              }}
            />
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={parseLimit(amountText()) === undefined}
              onClick={(event) => {
                const amount = parseLimit(amountText());
                if (amount === undefined) return;
                queue(
                  `Задать лимит ${formatPoolAmount(row.pool.unit, amount)} для ${accountName}`,
                  {
                    action: 'set_allocation',
                    ...target,
                    mode: 'pooled_cap',
                    limit_amount: amount,
                  },
                  event.currentTarget
                );
              }}
            >
              Задать
            </Button>
          </div>
          <div class="owner-note">
            {row.pool.unit.toUpperCase()} за {windowName(row.pool.window_kind)}
            {!row.pool.enabled ? ' · пул выключен' : ''}
          </div>
          <div class="owner-note">{describeOwn(allocation())}</div>
          <Show when={hasOwnLimit(allocation())}>
            <button
              type="button"
              class="owner-chip"
              onClick={(event) =>
                queue(
                  `Вернуть лимит тарифа для ${accountName}`,
                  {
                    action: 'set_allocation',
                    ...target,
                    mode: 'inherit_preset',
                    limit_amount: 0,
                  },
                  event.currentTarget
                )
              }
            >
              Вернуть лимит тарифа
            </button>
          </Show>
        </td>
        <td>
          <div>
            {describeEffective(allocation(), row.pool, row.account.plan_tier)}
          </div>
          <Show when={allocation()}>
            {(item) => (
              <QuotaSnapshot
                item={item()}
                unit={row.pool.unit}
                timezone={owner.timezone()}
                usageLive={usageLive()}
              />
            )}
          </Show>
        </td>
        <td>
          <div class="owner-row-actions owner-actions-inline">
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={
                !allocation() || effectiveMode(allocation()!) === 'blocked'
              }
              title="Прибавка к действующему лимиту на 24 часа"
              onClick={(event) =>
                queue(
                  `Выдать буст +${formatPoolAmount(row.pool.unit, boost)} (24 ч) для ${accountName}`,
                  {
                    action: 'grant_boost',
                    ...target,
                    extra_amount: boost,
                    ttl_hours: 24,
                    note: 'Временная прибавка из матрицы квот',
                  },
                  event.currentTarget
                )
              }
            >
              +{formatPoolAmount(row.pool.unit, boost)} буст
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              title="Действует только в этом пуле. Другие пулы продолжат работать."
              onClick={(event) => {
                const nextPaused = !allocation()?.ai_paused;
                queue(
                  nextPaused
                    ? `Приостановить пул «${row.pool.name}» для ${accountName}`
                    : `Возобновить пул «${row.pool.name}» для ${accountName}`,
                  { action: 'set_ai_pause', ...target, ai_paused: nextPaused },
                  event.currentTarget
                );
              }}
            >
              {allocation()?.ai_paused ? 'Включить пул' : 'Пауза пула'}
            </Button>
          </div>
        </td>
      </tr>
    );
  }

  return (
    <section aria-label="Нарезка лимитов" class="owner-section owner-stack">
      <h2>Нарезка лимитов</h2>
      <p class="owner-note">
        Сравните назначенные лимиты с настроенной ёмкостью после буфера.
        Калькулятор учитывает последнюю правку и все сохранённые персональные
        лимиты, включая аккаунты вне страницы. Лимиты, унаследованные от тарифа,
        доли пула и временные прибавки в сумму не входят.
      </p>
      <div
        class="owner-row-actions"
        role="group"
        aria-label="Представление квот"
      >
        <Button
          type="button"
          size="sm"
          variant={view() === 'pool' ? 'primary' : 'secondary'}
          aria-pressed={view() === 'pool'}
          onClick={() => {
            resetLocal();
            setView('pool');
          }}
        >
          По пулам
        </Button>
        <Button
          type="button"
          size="sm"
          variant={view() === 'account' ? 'primary' : 'secondary'}
          aria-pressed={view() === 'account'}
          onClick={() => {
            resetLocal();
            setView('account');
          }}
        >
          По аккаунтам
        </Button>
        <Button
          type="button"
          size="sm"
          variant={view() === 'presets' ? 'primary' : 'secondary'}
          aria-pressed={view() === 'presets'}
          onClick={() => {
            resetLocal();
            setView('presets');
          }}
        >
          Шаблоны тарифов
        </Button>
        <Show when={view() !== 'presets' && targetSearch()}>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => {
              resetLocal();
              setTargetSearch('');
            }}
          >
            Показать все аккаунты
          </Button>
        </Show>
        <label class="owner-interval">
          Основание{' '}
          <select
            value={reason()}
            onChange={(e) => setReason(e.currentTarget.value as OwnerReason)}
          >
            <option value="entitlement_change">Изменение лимитов</option>
            <option value="account_management">Управление аккаунтом</option>
            <option value="policy_change">Изменение политики</option>
          </select>
        </label>
      </div>
      <Show
        when={!matrix.loading() || matrix.data()}
        fallback={<OwnerLoading label="Загружаю матрицу квот…" />}
      >
        <Show
          when={!matrix.error()}
          fallback={
            <OwnerErrorView error={matrix.error()!} onRetry={matrix.refetch} />
          }
        >
          <Show when={view() === 'presets'}>
            <AllocationPresets pools={pools()} reason={reason()} />
          </Show>
          <Show when={view() !== 'presets'}>
            {/* Keyed: pressing the same button again is a new command. */}
            <Show when={pending()} keyed>
              {(command) => (
                <section
                  class="owner-card"
                  aria-label="Подтверждение изменения квоты"
                  tabIndex={-1}
                  ref={commandRegion}
                >
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    onClick={() => {
                      setPending(undefined);
                      returnFocus?.focus();
                    }}
                  >
                    Закрыть подтверждение
                  </Button>
                  <CommandRunner
                    draft={() => command}
                    onApplied={() => {
                      setDraft(undefined);
                      matrix.refetch();
                    }}
                  />
                </section>
              )}
            </Show>
            <Show
              when={pools().length}
              fallback={
                <OwnerEmpty label="Основных пулов пока нет. Настройте их в разделе «Источники и пулы»." />
              }
            >
              <Show
                when={view() === 'pool'}
                fallback={
                  <Show
                    when={activeAccount()}
                    keyed
                    fallback={
                      <OwnerEmpty label="По вашему запросу аккаунты не найдены. Ищите по имени или идентификатору." />
                    }
                  >
                    {(account) => (
                      <>
                        <div class="owner-form">
                          <label>
                            Аккаунт
                            <select
                              value={account.account_id}
                              onChange={(e) => {
                                resetLocal();
                                setAccountId(e.currentTarget.value);
                              }}
                            >
                              <For each={accounts()}>
                                {(item) => (
                                  <option value={item.account_id}>
                                    {displayAccount(item)}
                                  </option>
                                )}
                              </For>
                            </select>
                          </label>
                        </div>
                        <h3>{displayAccount(account)}</h3>
                        <div class="owner-note">
                          Тариф: {planLabel(account.plan_tier)} · Статус:{' '}
                          {accountStatusName(account.status)}
                        </div>
                        <AllocationTable byPool={false}>
                          <For each={pools()}>
                            {(pool) => (
                              <AllocationRow
                                account={account}
                                pool={pool}
                                heading={pool.name}
                                showPool
                              />
                            )}
                          </For>
                        </AllocationTable>
                      </>
                    )}
                  </Show>
                }
              >
                <div class="owner-form">
                  <label>
                    Пул
                    <select
                      value={activePool()?.pool_id}
                      onChange={(e) => {
                        resetLocal();
                        setPoolId(e.currentTarget.value);
                      }}
                    >
                      <For each={pools()}>
                        {(pool) => (
                          <option value={pool.pool_id}>{pool.name}</option>
                        )}
                      </For>
                    </select>
                  </label>
                </div>
                <Show when={activePool()} keyed>
                  {(pool) => {
                    const current = commitment(
                      pool.capacity.allocated,
                      pool.capacity.effective_cap,
                      pool.target_overcommit_pct
                    );
                    return (
                      <>
                        <article class="owner-card">
                          <div class="owner-card-head">
                            <h3>
                              {pool.name} · окно {windowName(pool.window_kind)}
                            </h3>
                            <div class="owner-row-actions owner-actions-inline">
                              <span
                                class={overcommitBadgeClass(current.state)}
                                title="Назначенные базовые лимиты ÷ эффективная ёмкость × 100"
                              >
                                Овербукинг {current.text} (цель ≤
                                {pool.target_overcommit_pct}%)
                              </span>
                              <Show when={pool.fallback_pool_id}>
                                <span class="owner-badge owner-badge-free">
                                  ↳ Бесплатные модели
                                </span>
                              </Show>
                            </div>
                          </div>
                          <p>
                            Настроенная ёмкость после буфера{' '}
                            <code>
                              {formatPoolAmount(
                                pool.unit,
                                pool.capacity.effective_cap
                              )}
                            </code>{' '}
                            · выделено{' '}
                            <code>
                              {formatPoolAmount(
                                pool.unit,
                                pool.capacity.allocated
                              )}
                            </code>{' '}
                            · использование пула: недоступно
                          </p>
                          <div role="status">
                            <Show when={projected()}>
                              {(estimate) => (
                                <span
                                  class={overcommitBadgeClass(estimate().state)}
                                >
                                  После правки: {estimate().text}
                                </span>
                              )}
                            </Show>
                          </div>
                        </article>
                        <Show
                          when={accounts().length}
                          fallback={
                            <OwnerEmpty label="По вашему запросу аккаунты не найдены. Ищите по имени или идентификатору." />
                          }
                        >
                          <AllocationTable byPool>
                            <For each={accounts()}>
                              {(account) => (
                                <AllocationRow
                                  account={account}
                                  pool={pool}
                                  heading={displayAccount(account)}
                                />
                              )}
                            </For>
                          </AllocationTable>
                        </Show>
                      </>
                    );
                  }}
                </Show>
              </Show>
              <Show when={cursors().length || matrix.data()?.next_after}>
                <nav class="owner-row-actions" aria-label="Страницы аккаунтов">
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    disabled={!cursors().length}
                    onClick={() => openPage(cursors().slice(0, -1))}
                  >
                    Предыдущая страница
                  </Button>
                  <span class="owner-note">
                    Страница {cursors().length + 1} · по {PAGE_LIMIT} аккаунтов,
                    от новых к старым
                  </span>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    disabled={!matrix.data()?.next_after}
                    onClick={() => {
                      const next = matrix.data()?.next_after;
                      if (next) openPage([...cursors(), next]);
                    }}
                  >
                    Следующая страница
                  </Button>
                </nav>
              </Show>
            </Show>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

/** The limit each plan gives in a pool. Shown here and with the plans. */
export function AllocationPresets(props: {
  pools: MatrixPool[];
  reason: OwnerReason;
}) {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery<{ presets: AllocationPreset[] }>(
    () => 'allocations:presets',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'allocations', { view: 'presets' })
        .then((page) => page as { presets: AllocationPreset[] })
  );
  const [editor, setEditor] = createSignal<{ preset?: AllocationPreset }>();
  const [saved, setSaved] = createSignal(false);
  let formRegion!: HTMLElement;
  let presetRegion!: HTMLElement;
  let returnFocus: HTMLElement | undefined;
  const open = (target: HTMLElement, preset?: AllocationPreset) => {
    setSaved(false);
    returnFocus = target;
    setEditor({ preset });
    formRegion.focus();
  };
  const close = () => {
    setEditor(undefined);
    (returnFocus?.isConnected ? returnFocus : presetRegion).focus();
    returnFocus = undefined;
  };
  const poolById = createMemo(
    () => new Map(props.pools.map((pool) => [pool.pool_id, pool]))
  );

  return (
    <section
      class="owner-stack"
      aria-label="Шаблоны тарифов"
      tabIndex={-1}
      ref={presetRegion}
    >
      <h3>Шаблоны тарифов</h3>
      <p class="owner-note">
        Шаблон хранит базовый лимит тарифа для одного пула и разрешение на
        бесплатный резерв. Изменение шаблона не заменяет персональные
        назначения. Для сохранения требуется ключ доступа.
      </p>
      <Show when={saved()}>
        <p role="status" class="owner-status owner-status-ok">
          Шаблон тарифа сохранён.
        </p>
      </Show>
      <Show
        when={!result.loading()}
        fallback={<OwnerLoading label="Загружаю шаблоны тарифов…" />}
      >
        <Show
          when={!result.error()}
          fallback={
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          }
        >
          <Show when={result.data()}>
            {(page) => (
              <>
                <div>
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    disabled={!props.pools.length}
                    onClick={(event) => open(event.currentTarget)}
                  >
                    Добавить шаблон
                  </Button>
                  <Show when={!props.pools.length}>
                    <p class="owner-note">Сначала настройте основной пул.</p>
                  </Show>
                </div>
                <Show when={editor()} keyed>
                  {(selection) => (
                    <section
                      class="owner-card"
                      ref={formRegion}
                      tabIndex={-1}
                      aria-label="Редактор шаблона тарифа"
                      onKeyDown={(event) => {
                        if (event.key === 'Escape' && !event.defaultPrevented)
                          close();
                      }}
                    >
                      <div class="owner-card-head">
                        <h4>
                          {selection.preset
                            ? `Тариф ${planName(selection.preset.tier)}`
                            : 'Новый шаблон'}
                        </h4>
                        <Button
                          type="button"
                          size="sm"
                          variant="secondary"
                          onClick={close}
                        >
                          Закрыть редактор
                        </Button>
                      </div>
                      <PresetForm
                        preset={selection.preset}
                        pools={props.pools}
                        existing={page().presets}
                        reason={props.reason}
                        onApplied={() => {
                          close();
                          setSaved(true);
                          result.refetch();
                        }}
                      />
                    </section>
                  )}
                </Show>
                <Show
                  when={page().presets.length}
                  fallback={
                    <OwnerEmpty label="Шаблонов тарифов пока нет. Добавьте первый шаблон для основного пула." />
                  }
                >
                  <div
                    class="owner-table-scroll"
                    role="region"
                    aria-label="Сохранённые шаблоны тарифов"
                    tabIndex={0}
                  >
                    <table class="owner-table">
                      <thead>
                        <tr>
                          <th scope="col">Тариф</th>
                          <th scope="col">Пул</th>
                          <th scope="col">Лимит на окно</th>
                          <th scope="col">Бесплатный резерв</th>
                          <th scope="col">Действия</th>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={page().presets}>
                          {(preset) => {
                            const pool = () => poolById().get(preset.pool_id);
                            return (
                              <tr>
                                <th scope="row">
                                  {planName(preset.tier)}
                                  <Show when={!isPresetTier(preset.tier)}>
                                    <div class="owner-note">
                                      Не действует: такого тарифа нет
                                    </div>
                                  </Show>
                                </th>
                                <td>{pool()?.name ?? preset.pool_id}</td>
                                <td>
                                  {pool()
                                    ? formatPoolAmount(
                                        pool()!.unit,
                                        preset.limit_amount
                                      )
                                    : preset.limit_amount}
                                </td>
                                <td>
                                  {preset.allow_free_fallback
                                    ? 'Разрешён'
                                    : 'Запрещён'}
                                </td>
                                <td>
                                  <Button
                                    type="button"
                                    size="sm"
                                    variant="secondary"
                                    disabled={!pool()}
                                    aria-label={`Изменить шаблон ${planName(preset.tier)} · ${pool()?.name ?? preset.pool_id}`}
                                    onClick={(event) =>
                                      open(event.currentTarget, preset)
                                    }
                                  >
                                    Изменить
                                  </Button>
                                </td>
                              </tr>
                            );
                          }}
                        </For>
                      </tbody>
                    </table>
                  </div>
                </Show>
              </>
            )}
          </Show>
        </Show>
      </Show>
    </section>
  );
}

function PresetForm(props: {
  preset?: AllocationPreset;
  pools: MatrixPool[];
  existing: AllocationPreset[];
  reason: OwnerReason;
  onApplied: () => void;
}) {
  const [tier, setTier] = createSignal(props.preset?.tier ?? '');
  const [poolId, setPoolId] = createSignal(props.preset?.pool_id ?? '');
  const [amount, setAmount] = createSignal(
    String(props.preset?.limit_amount ?? '')
  );
  const [fallback, setFallback] = createSignal(
    props.preset?.allow_free_fallback ?? false
  );
  const activePool = createMemo(() =>
    props.pools.find((pool) => pool.pool_id === poolId())
  );
  const draft = createMemo((): CommandDraft => {
    const normalizedTier = tier().trim();
    const limit = parseLimit(amount());
    const duplicate =
      !props.preset &&
      props.existing.some(
        (item) => item.tier === normalizedTier && item.pool_id === poolId()
      );
    const error = !normalizedTier
      ? 'Выберите тариф.'
      : !activePool()
        ? 'Выберите основной пул.'
        : limit === undefined
          ? 'Укажите лимит на окно: число не меньше нуля.'
          : duplicate
            ? 'Этот шаблон уже существует. Откройте его из списка для изменения.'
            : undefined;
    return {
      label: 'Сохранить шаблон тарифа',
      supported: !error,
      unsupportedReason: error,
      command: {
        command_id: '',
        reason: props.reason,
        action: {
          kind: 'change',
          domain: 'allocations',
          input: {
            action: 'upsert_preset',
            tier: normalizedTier,
            pool_id: poolId(),
            limit_amount: limit,
            allow_free_fallback: fallback(),
          },
        },
      },
    };
  });
  return (
    <>
      <div class="owner-form owner-form-grid">
        <label>
          Тариф
          <select
            value={tier()}
            disabled={!!props.preset}
            onChange={(event) => setTier(event.currentTarget.value)}
          >
            <option value="">Выберите тариф</option>
            <For each={PRESET_TIERS}>
              {(name) => <option value={name}>{planName(name)}</option>}
            </For>
            <Show when={props.preset && !isPresetTier(props.preset.tier)}>
              <option value={props.preset?.tier}>
                {planName(props.preset?.tier ?? '')}
              </option>
            </Show>
          </select>
        </label>
        <label>
          Пул для шаблона
          <select
            value={poolId()}
            disabled={!!props.preset}
            onChange={(event) => setPoolId(event.currentTarget.value)}
          >
            <option value="">Выберите пул</option>
            <For each={props.pools}>
              {(pool) => <option value={pool.pool_id}>{pool.name}</option>}
            </For>
          </select>
        </label>
        <label>
          Лимит шаблона
          <input
            type="number"
            min="0"
            step="any"
            value={amount()}
            aria-label="Лимит шаблона"
            aria-describedby={activePool() ? 'owner-preset-unit' : undefined}
            onInput={(event) => setAmount(event.currentTarget.value)}
          />
          <Show when={activePool()}>
            {(pool) => (
              <small id="owner-preset-unit">
                {pool().unit.toUpperCase()} за {windowName(pool().window_kind)}
              </small>
            )}
          </Show>
        </label>
        <label class="owner-inline-check">
          <input
            type="checkbox"
            checked={fallback()}
            onChange={(event) => setFallback(event.currentTarget.checked)}
          />
          Разрешить бесплатный резерв
        </label>
      </div>
      <CommandRunner draft={draft} onApplied={props.onApplied} />
    </>
  );
}

const MODE = {
  inherit_preset: 'По тарифу',
  pooled_cap: 'Фиксированный',
  percent_of_pool: 'Доля пула',
  blocked: 'Заблокирован',
} satisfies Record<AccountPoolAllocationItem['mode'], string>;

function QuotaSnapshot(props: {
  item: AccountPoolAllocationItem;
  unit: string;
  timezone: string;
  usageLive: boolean;
}) {
  // Usage is shown only when the server vouches for it and sent the amounts.
  const usage = () => {
    const { used_in_window: used, remaining } = props.item;
    if (!props.usageLive || used === undefined || remaining === undefined)
      return undefined;
    return { used, remaining };
  };
  const total = () => props.item.total_limit ?? props.item.limit_amount;
  return (
    <>
      <Show when={props.item.ai_paused}>
        <div>ИИ на паузе</div>
      </Show>
      <Show when={props.item.active_boost > 0}>
        <div class="owner-note">
          Временная прибавка: +
          {formatPoolAmount(props.unit, props.item.active_boost)}
        </div>
      </Show>
      <Show when={props.item.allow_free_fallback !== undefined}>
        <div class="owner-note">
          Бесплатный резерв:{' '}
          {props.item.allow_free_fallback ? 'разрешён' : 'не разрешён'}
        </div>
      </Show>
      <Show
        when={usage()}
        fallback={<div class="owner-note">Использование: недоступно</div>}
      >
        {(live) => (
          <>
            <code>
              {formatPoolAmount(props.unit, live().used)} из{' '}
              {formatPoolAmount(props.unit, total())}
            </code>
            <div>
              {live().remaining <= 0 && total() > 0
                ? 'Лимит исчерпан'
                : `Остаток ${formatPoolAmount(props.unit, live().remaining)}`}
            </div>
            <Show when={props.item.fallback_requests_24h !== undefined}>
              <div class="owner-note">{`${props.item.fallback_requests_24h} переключения за 24 ч`}</div>
            </Show>
            <Show when={props.item.window_reset_at}>
              {(reset) => (
                <div class="owner-note">
                  Сброс:{' '}
                  <time dateTime={reset()}>
                    {new Date(reset()).toLocaleString('ru-RU', {
                      timeZone: props.timezone,
                    })}
                  </time>
                </div>
              )}
            </Show>
          </>
        )}
      </Show>
    </>
  );
}

function AllocationTable(props: { byPool: boolean; children: JSX.Element }) {
  return (
    <div
      class="owner-table-scroll"
      role="region"
      aria-label="Назначения лимитов"
      tabIndex={0}
    >
      <table class="owner-table">
        <thead>
          <tr>
            <th scope="col">{props.byPool ? 'Аккаунт' : 'Пул'}</th>
            <th scope="col">Заданный лимит</th>
            <th scope="col">Действующий лимит</th>
            <th scope="col">Действия</th>
          </tr>
        </thead>
        <tbody>{props.children}</tbody>
      </table>
    </div>
  );
}
