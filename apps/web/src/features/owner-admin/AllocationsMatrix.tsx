import { createMemo, createSignal, For, Show } from 'solid-js';
import type {
  AccountAllocationRow,
  AllocationsMatrixResponse,
  OwnerReason,
} from './client';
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

/**
 * Pooled overcommit quota matrix: slices supply pools across users, tracks
 * remaining capacity per user vs live pool capacity, and supports one-time
 * boosts and per-pool AI pauses with free-model fallback visibility.
 */
export function AllocationsMatrix(props: { search: string }) {
  const owner = useOwnerAdmin();
  const [viewMode, setViewMode] = createSignal<'by-pool' | 'summary'>(
    'by-pool'
  );
  const [selectedPoolId, setSelectedPoolId] =
    createSignal<string>('pool_claude_max');
  const [pending, setPending] = createSignal<CommandDraft | undefined>(
    undefined
  );
  const [draftLimits, setDraftLimits] = createSignal<Record<string, string>>(
    {}
  );
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');

  const matrix = useOwnerQuery<AllocationsMatrixResponse>(
    () => `allocations:matrix:${props.search.trim()}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'allocations', {
          view: 'matrix',
          ...(props.search.trim() ? { search: props.search.trim() } : {}),
          limit: 50,
        })
        .then((page) => {
          owner.setFreshness(`квоты от ${new Date().toLocaleTimeString()}`);
          return page as AllocationsMatrixResponse;
        })
  );

  const pools = createMemo(() => matrix.data()?.pools ?? []);
  const activePool = createMemo(
    () => pools().find((p) => p.pool_id === selectedPoolId()) ?? pools()[0]
  );
  const accounts = createMemo(() => matrix.data()?.accounts ?? []);

  const findAlloc = (acc: AccountAllocationRow, poolId: string) =>
    acc.allocations.find((a) => a.pool_id === poolId);

  const queueSetAllocation = (
    acc: AccountAllocationRow,
    poolId: string,
    amountStr: string
  ) => {
    const amount = Number(amountStr);
    if (!Number.isFinite(amount) || amount < 0) return;
    setPending({
      label: `Задать лимит ${amount} для ${acc.handle ? `@${acc.handle}` : acc.account_id} в ${poolId}`,
      supported: true,
      command: {
        command_id: '',
        reason: reason(),
        action: {
          kind: 'change',
          domain: 'allocations',
          input: {
            action: 'set_allocation',
            account_id: acc.account_id,
            pool_id: poolId,
            mode: 'pooled_cap',
            limit_amount: amount,
          },
        },
      },
    });
  };

  const queueGrantBoost = (
    acc: AccountAllocationRow,
    poolId: string,
    unit: string
  ) => {
    const delta = unit === 'usd' ? 5 : 10;
    setPending({
      label: `Выдать буст +${formatPoolAmount(unit, delta)} (24ч) для ${acc.handle ? `@${acc.handle}` : acc.account_id}`,
      supported: true,
      command: {
        command_id: '',
        reason: 'entitlement_change',
        action: {
          kind: 'change',
          domain: 'allocations',
          input: {
            action: 'grant_boost',
            account_id: acc.account_id,
            pool_id: poolId,
            extra_amount: delta,
            ttl_hours: 24,
            note: 'Быстрый буст из матрицы квот',
          },
        },
      },
    });
  };

  const queueTogglePause = (
    acc: AccountAllocationRow,
    poolId: string,
    nextPaused: boolean
  ) => {
    setPending({
      label: nextPaused
        ? `Поставить ИИ на паузу для ${acc.handle ? `@${acc.handle}` : acc.account_id}`
        : `Возобновить ИИ для ${acc.handle ? `@${acc.handle}` : acc.account_id}`,
      supported: true,
      command: {
        command_id: '',
        reason: 'account_management',
        action: {
          kind: 'change',
          domain: 'allocations',
          input: {
            action: 'set_ai_pause',
            account_id: acc.account_id,
            pool_id: poolId,
            ai_paused: nextPaused,
          },
        },
      },
    });
  };

  return (
    <section aria-label="Нарезка лимитов" class="owner-section">
      <h2>Нарезка лимитов</h2>
      <p class="owner-note">
        Общий пул с контролируемым овербукингом: сравнивайте суммарно розданные
        лимиты с эффективной ёмкостью API. При исчерпании окна или личной квоты
        трафик уходит в пул «Бесплатные модели».
      </p>

      <div class="owner-row-actions" style={{ 'margin-bottom': '10px' }}>
        <button
          type="button"
          class={`owner-btn ${viewMode() === 'by-pool' ? 'owner-btn-primary' : ''}`}
          onClick={() => setViewMode('by-pool')}
        >
          По пулам
        </button>
        <button
          type="button"
          class={`owner-btn ${viewMode() === 'summary' ? 'owner-btn-primary' : ''}`}
          onClick={() => setViewMode('summary')}
        >
          Сводная матрица
        </button>
        <label class="owner-interval">
          Основание
          <select
            aria-label="Основание изменения квот"
            value={reason()}
            onChange={(e) => setReason(e.currentTarget.value as OwnerReason)}
          >
            <option value="entitlement_change">entitlement_change</option>
            <option value="account_management">account_management</option>
            <option value="policy_change">policy_change</option>
          </select>
        </label>
      </div>

      <Show
        when={!matrix.loading()}
        fallback={<OwnerLoading label="Загружаю матрицу квот…" />}
      >
        <Show
          when={!matrix.error()}
          fallback={
            <OwnerErrorView error={matrix.error()!} onRetry={matrix.refetch} />
          }
        >
          <Show when={pending()}>
            {(draft) => (
              <div class="owner-card" style={{ 'margin-bottom': '12px' }}>
                <div class="owner-card-head">
                  <strong>Подтверждение изменения квоты</strong>
                  <button
                    type="button"
                    class="owner-btn"
                    onClick={() => setPending(undefined)}
                  >
                    Скрыть
                  </button>
                </div>
                <CommandRunner
                  draft={draft}
                  onApplied={() => {
                    setPending(undefined);
                    matrix.refetch();
                  }}
                />
              </div>
            )}
          </Show>

          <Show
            when={pools().length > 0}
            fallback={
              <OwnerEmpty label="Пусто: сначала настройте пулы мощности в разделе «Источники и пулы»." />
            }
          >
            <Show
              when={viewMode() === 'by-pool' && activePool()}
              fallback={
                <div class="owner-card">
                  <table class="owner-table">
                    <thead>
                      <tr>
                        <th>Пользователь</th>
                        <For each={pools()}>
                          {(p) => (
                            <th>
                              {p.name} ({p.capacity.overcommit_pct}%)
                            </th>
                          )}
                        </For>
                      </tr>
                    </thead>
                    <tbody>
                      <For each={accounts()}>
                        {(acc) => (
                          <tr>
                            <td>
                              <code>
                                {acc.handle ? `@${acc.handle}` : acc.account_id}
                              </code>
                            </td>
                            <For each={pools()}>
                              {(p) => {
                                const item = findAlloc(acc, p.pool_id);
                                return (
                                  <td>
                                    <Show when={item} fallback="—">
                                      {(a) =>
                                        a().remaining <= 0 &&
                                        a().total_limit > 0 ? (
                                          <span class="owner-badge owner-badge-free">
                                            Free Pool
                                          </span>
                                        ) : (
                                          <code>
                                            {formatPoolAmount(
                                              p.unit,
                                              a().remaining
                                            )}{' '}
                                            /{' '}
                                            {formatPoolAmount(
                                              p.unit,
                                              a().total_limit
                                            )}
                                          </code>
                                        )
                                      }
                                    </Show>
                                  </td>
                                );
                              }}
                            </For>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </div>
              }
            >
              {(pool) => (
                <>
                  <div
                    class="owner-row-actions"
                    style={{ 'margin-bottom': '10px' }}
                  >
                    <For each={pools()}>
                      {(p) => (
                        <button
                          type="button"
                          class={`owner-btn ${p.pool_id === pool().pool_id ? 'owner-btn-primary' : ''}`}
                          onClick={() => setSelectedPoolId(p.pool_id)}
                        >
                          {p.name} ({p.capacity.overcommit_pct}%)
                        </button>
                      )}
                    </For>
                  </div>

                  <div class="owner-card" style={{ 'margin-bottom': '12px' }}>
                    <div class="owner-card-head">
                      <div>
                        <h3>
                          {pool().name} · окно {pool().window_kind}
                        </h3>
                        <div class="owner-note">
                          Эфф. ёмкость:{' '}
                          <code>
                            {formatPoolAmount(
                              pool().unit,
                              pool().capacity.effective_cap
                            )}
                          </code>{' '}
                          · Выделено:{' '}
                          <code>
                            {formatPoolAmount(
                              pool().unit,
                              pool().capacity.allocated
                            )}
                          </code>{' '}
                          · Осталось в пуле:{' '}
                          <code>
                            {formatPoolAmount(
                              pool().unit,
                              pool().capacity.remaining
                            )}
                          </code>
                        </div>
                      </div>
                      <div
                        class="owner-row-actions"
                        style={{ 'margin-top': 0 }}
                      >
                        <span
                          class={overcommitBadgeClass(
                            pool().capacity.overcommit_state
                          )}
                        >
                          Овербукинг {pool().capacity.overcommit_pct}%
                        </span>
                        <Show when={pool().fallback_pool_id}>
                          <span class="owner-badge owner-badge-free">
                            ↳ Бесплатные модели
                          </span>
                        </Show>
                      </div>
                    </div>
                  </div>

                  <Show
                    when={accounts().length > 0}
                    fallback={
                      <OwnerEmpty label="Пусто: аккаунтов для распределения не найдено." />
                    }
                  >
                    <table class="owner-table">
                      <thead>
                        <tr>
                          <th>Аккаунт</th>
                          <th>Тариф</th>
                          <th>Лимит на окно</th>
                          <th>Использовано / Остаток</th>
                          <th>Fallback (24ч)</th>
                          <th>Действия</th>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={accounts()}>
                          {(acc) => {
                            const alloc = createMemo(() =>
                              findAlloc(acc, pool().pool_id)
                            );
                            const key = () =>
                              `${acc.account_id}:${pool().pool_id}`;
                            const inputVal = () =>
                              draftLimits()[key()] ??
                              String(alloc()?.limit_amount ?? 0);
                            return (
                              <tr>
                                <td>
                                  <code>
                                    {acc.handle
                                      ? `@${acc.handle}`
                                      : acc.account_id}
                                  </code>
                                </td>
                                <td>{acc.plan_tier ?? '—'}</td>
                                <td>
                                  <div
                                    class="owner-row-actions"
                                    style={{ 'margin-top': 0 }}
                                  >
                                    <input
                                      aria-label={`Лимит ${acc.handle ?? acc.account_id}`}
                                      type="number"
                                      min="0"
                                      step="5"
                                      style={{ width: '80px' }}
                                      value={inputVal()}
                                      onInput={(e) =>
                                        setDraftLimits((prev) => ({
                                          ...prev,
                                          [key()]: e.currentTarget.value,
                                        }))
                                      }
                                    />
                                    <button
                                      type="button"
                                      class="owner-btn"
                                      onClick={() =>
                                        queueSetAllocation(
                                          acc,
                                          pool().pool_id,
                                          inputVal()
                                        )
                                      }
                                    >
                                      Задать
                                    </button>
                                  </div>
                                </td>
                                <td>
                                  <Show when={alloc()} fallback="не задано">
                                    {(a) => (
                                      <span>
                                        <code>
                                          {formatPoolAmount(
                                            pool().unit,
                                            a().used_in_window
                                          )}{' '}
                                          /{' '}
                                          {formatPoolAmount(
                                            pool().unit,
                                            a().total_limit
                                          )}
                                        </code>{' '}
                                        ·{' '}
                                        <strong>
                                          {a().remaining <= 0 &&
                                          a().total_limit > 0
                                            ? 'В Free Pool'
                                            : `ост. ${formatPoolAmount(pool().unit, a().remaining)}`}
                                        </strong>
                                      </span>
                                    )}
                                  </Show>
                                </td>
                                <td>{alloc()?.fallback_requests_24h ?? 0}</td>
                                <td
                                  class="owner-row-actions"
                                  style={{ 'margin-top': 0 }}
                                >
                                  <button
                                    type="button"
                                    class="owner-btn"
                                    onClick={() =>
                                      queueGrantBoost(
                                        acc,
                                        pool().pool_id,
                                        pool().unit
                                      )
                                    }
                                  >
                                    +{pool().unit === 'usd' ? '$5' : '10 RU'}{' '}
                                    буст
                                  </button>
                                  <button
                                    type="button"
                                    class="owner-btn"
                                    onClick={() =>
                                      queueTogglePause(
                                        acc,
                                        pool().pool_id,
                                        !(alloc()?.ai_paused ?? false)
                                      )
                                    }
                                  >
                                    {alloc()?.ai_paused
                                      ? 'Включить ИИ'
                                      : 'Пауза ИИ'}
                                  </button>
                                </td>
                              </tr>
                            );
                          }}
                        </For>
                      </tbody>
                    </table>
                  </Show>
                </>
              )}
            </Show>
          </Show>
        </Show>
      </Show>
    </section>
  );
}
