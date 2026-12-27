import { Button } from '@ui/components/Button';
import { createMemo, For, Show } from 'solid-js';
import type { SupplyDashboard, SupplyPoolRow } from './client';
import { windowName } from './labels';
import {
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import { formatPoolAmount, overcommitBadgeClass } from './SupplyPools';

export function OwnerOverview() {
  const owner = useOwnerAdmin();
  const supply = useOwnerQuery<SupplyDashboard>(
    () => 'overview:supply',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'supply', { view: 'dashboard' })
        .then((data) => data as SupplyDashboard)
  );
  const totals = createMemo(() => {
    const snapshot = supply.data();
    let sources = 0;
    let unbound = 0;
    let limited = 0;
    let enabled = 0;
    for (const pool of snapshot?.pools ?? []) {
      if (pool.enabled) enabled += 1;
      for (const source of pool.sources) {
        sources += 1;
        if (!source.route_provider) unbound += 1;
        if (
          snapshot?.telemetry_state === 'live' &&
          source.telemetry_live &&
          source.status !== 'healthy'
        )
          limited += 1;
      }
    }
    return { sources, unbound, limited, enabled };
  });
  return (
    <section aria-label="Обзор" class="owner-section owner-stack">
      <div class="owner-card-head">
        <div>
          <h2>Мощность и резерв сейчас</h2>
          <p class="owner-note">
            Состояние на момент снимка, а не за период сводки. У каждого пула
            своё окно, оно указано в карточке.
          </p>
        </div>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={supply.refetch}
          disabled={supply.loading()}
        >
          Обновить мощность
        </Button>
      </div>
      <Show
        when={!supply.loading() || supply.data()}
        fallback={<OwnerLoading label="Загружаю обзор ёмкости…" />}
      >
        <Show
          when={!supply.error()}
          fallback={
            <OwnerErrorView error={supply.error()!} onRetry={supply.refetch} />
          }
        >
          <Show when={supply.data()}>
            {(data) => (
              <>
                <Show
                  when={data().telemetry_state === 'live'}
                  fallback={
                    <div class="owner-status" role="status">
                      {data().telemetry_state === 'unavailable'
                        ? 'Нет связи со шлюзом.'
                        : 'Телеметрия шлюза не подключена.'}{' '}
                      Ниже только настройки. Текущая ёмкость, расход и
                      переключения неизвестны.
                    </div>
                  }
                >
                  <p class="owner-note">
                    <Show
                      when={data().generated_at}
                      fallback="Время снимка не указано"
                    >
                      {(generated) => (
                        <>
                          Снимок шлюза:{' '}
                          <time dateTime={generated()}>
                            {new Date(generated()).toLocaleString('ru-RU', {
                              timeZone: owner.timezone(),
                            })}
                          </time>
                        </>
                      )}
                    </Show>
                  </p>
                </Show>
                <dl class="owner-metrics" aria-label="Сводка мощности">
                  <div>
                    <dt>Пулы включены</dt>
                    <dd>
                      {totals().enabled} <small>из {data().pools.length}</small>
                    </dd>
                  </div>
                  <div>
                    <dt>Источники в каталоге</dt>
                    <dd>
                      {totals().sources}{' '}
                      <small>без привязки: {totals().unbound}</small>
                    </dd>
                  </div>
                  <div>
                    <dt>С ограничениями / на паузе</dt>
                    <dd>
                      {data().telemetry_state === 'live'
                        ? totals().limited
                        : '—'}
                    </dd>
                  </div>
                  <div>
                    <dt>Переходы на резерв за 24 ч</dt>
                    <dd>
                      {data().telemetry_state === 'live'
                        ? (data().total_fallback_requests_24h ?? '—')
                        : '—'}
                    </dd>
                  </div>
                </dl>
                <Show
                  when={data().pools.length}
                  fallback={
                    <div class="owner-stack">
                      <OwnerEmpty label="Пулы не настроены. После настройки здесь появятся текущие окна и остатки." />
                      <div>
                        <Button
                          type="button"
                          size="sm"
                          variant="secondary"
                          onClick={() => owner.setSection('supply')}
                        >
                          Настроить источники и пулы
                        </Button>
                      </div>
                    </div>
                  }
                >
                  <div class="owner-pool-grid">
                    <For each={data().pools}>
                      {(pool) => (
                        <PoolOverview
                          pool={pool}
                          live={
                            data().telemetry_state === 'live' &&
                            pool.telemetry_live === true
                          }
                        />
                      )}
                    </For>
                  </div>
                </Show>
                <details class="owner-note">
                  <summary>Как считать показатели</summary>
                  <p>
                    Эффективная ёмкость — объём после вычета буфера. Остаток
                    равен ёмкости минус расход в текущем окне, но не опускается
                    ниже нуля. Овербукинг — отношение розданных базовых лимитов
                    к ёмкости, а не расход. Например, 120 RU на 100 RU ёмкости —
                    120%. Не складывайте пулы с разными единицами или окнами.
                  </p>
                </details>
              </>
            )}
          </Show>
        </Show>
      </Show>
    </section>
  );
}

function PoolOverview(props: { pool: SupplyPoolRow; live: boolean }) {
  const owner = useOwnerAdmin();
  const pool = props.pool;
  const free = pool.pool_role === 'fallback_free';
  return (
    <article
      class={`owner-card owner-overview-pool ${free ? 'owner-card-free' : ''}`}
    >
      <div class="owner-card-head">
        <h3>{pool.name}</h3>
        <Show when={!pool.enabled}>
          <span class="owner-badge owner-badge-warn">Выключен</span>
        </Show>
      </div>
      <Show
        when={!free}
        fallback={
          <p class="owner-note">
            Бесплатный резерв · {pool.sources.length} источников ·{' '}
            {pool.soft_rpm_per_user == null
              ? 'личный предел не задан'
              : `${pool.soft_rpm_per_user} запросов в минуту на аккаунт`}
            {!props.live ? ' · текущая доступность неизвестна' : ''}
          </p>
        }
      >
        <p class="owner-note">
          Окно {windowName(pool.window_kind)} · буфер {pool.safe_buffer_pct}%
        </p>
        <Show
          when={props.live && pool.capacity}
          keyed
          fallback={
            <p class="owner-note">Текущая ёмкость и расход неизвестны.</p>
          }
        >
          {(cap) => (
            <>
              <p class="owner-pool-reading">
                <strong>{formatPoolAmount(pool.unit, cap.remaining)}</strong>{' '}
                <span>
                  осталось из {formatPoolAmount(pool.unit, cap.effective_cap)}
                </span>
              </p>
              <Show
                when={cap.effective_cap > 0}
                fallback={
                  <p class="owner-note">В этом окне нет доступной ёмкости.</p>
                }
              >
                <meter
                  class="owner-pool-meter"
                  aria-label={`Использовано в пуле ${pool.name}`}
                  min={0}
                  max={cap.effective_cap}
                  value={Math.min(cap.used, cap.effective_cap)}
                />
              </Show>
              <div class="owner-pool-foot">
                <span>
                  Использовано{' '}
                  <code>{formatPoolAmount(pool.unit, cap.used)}</code>
                </span>
                <span>
                  Роздано{' '}
                  <code>{formatPoolAmount(pool.unit, cap.allocated)}</code>
                </span>
                <span class={overcommitBadgeClass(cap.overcommit_state)}>
                  {cap.effective_cap === 0 && cap.allocated > 0
                    ? 'Роздано без ёмкости'
                    : `Овербукинг ${cap.overcommit_pct}%`}{' '}
                  · цель ≤{pool.target_overcommit_pct}%
                </span>
              </div>
            </>
          )}
        </Show>
        <p class="owner-note">
          <Show when={props.live && pool.assigned_accounts !== undefined}>
            {pool.assigned_accounts} аккаунтов с назначениями ·{' '}
          </Show>
          {pool.fallback_pool_id
            ? props.live && pool.fallback_requests_24h !== undefined
              ? `${pool.fallback_requests_24h} переходов на резерв за 24 ч`
              : 'резерв настроен; число переходов неизвестно'
            : 'резерв не настроен'}
        </p>
      </Show>
      <div class="owner-row-actions">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          aria-label={
            free
              ? `Настроить пул ${pool.name}`
              : `Открыть лимиты пула ${pool.name}`
          }
          onClick={() =>
            free
              ? owner.setSection('supply')
              : owner.openAllocations('pool', pool.pool_id)
          }
        >
          {free ? 'Настроить резерв' : 'Открыть лимиты'}
        </Button>
      </div>
    </article>
  );
}
