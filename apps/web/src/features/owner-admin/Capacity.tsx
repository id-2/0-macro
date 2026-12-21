import { createMemo, createSignal, For, Show } from 'solid-js';
import type { SupplyDashboard } from './client';
import {
  formatUnknown,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

const RESOURCE_LABELS: Record<string, string> = {
  concurrency: 'Параллельные запросы',
  rate: 'Запросы в минуту',
  tokens_in: 'Входящие токены в минуту',
  tokens_out: 'Исходящие токены в минуту',
  window_quota: 'Запросы в сутки',
  money: 'Стоимость, микроUSD в сутки',
  new_users: 'Новые пользователи, запросы в минуту',
};

// Response of owner_capacity::read. Supply headroom and historical demand
// are separate measures; a configured cap is not observed availability.
type Forecast = {
  pool: { provider: string; models: string[] };
  window_days: number;
  days_with_facts: number;
  demand_minutes: number;
  scenario: boolean;
  resources: Array<{
    resource: string;
    observed_peak: number | null;
    recommended: number | null;
    recommended_upper: number | null;
    available: number | null;
  }>;
};

export function Capacity() {
  const owner = useOwnerAdmin();
  const [selection, select] = createSignal('');
  const dashboard = useOwnerQuery<SupplyDashboard>(
    () => 'supply:dashboard',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'supply', { view: 'dashboard' })
        .then((supply) => supply as SupplyDashboard)
  );
  const choices = createMemo(() =>
    (dashboard.data()?.pools ?? []).flatMap((pool) => {
      if (!pool.enabled) return [];
      const byProvider = new Map<string, Set<string>>();
      for (const source of pool.sources) {
        const provider = source.route_provider;
        if (!provider || source.models.length === 0) continue;
        const models = byProvider.get(provider) ?? new Set<string>();
        for (const model of source.models) models.add(model);
        byProvider.set(provider, models);
      }
      return Array.from(byProvider, ([provider, models]) => ({
        id: JSON.stringify([pool.pool_id, provider]),
        label: `${pool.name} · ${provider}`,
        provider,
        models: Array.from(models).sort(),
      }));
    })
  );
  const selected = createMemo(
    () => choices().find((option) => option.id === selection()) ?? choices()[0]
  );
  const query = createMemo(() => {
    const option = selected();
    if (!option) return undefined;
    return {
      view: 'forecast',
      provider: option.provider,
      models: option.models,
    };
  });
  const forecast = useOwnerQuery<Forecast>(
    () => (query() ? `capacity:${JSON.stringify(query())}` : undefined),
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'capacity', query()!)
        .then((result) => result as Forecast)
  );

  return (
    <section aria-label="Мощность" class="owner-section">
      <h2>Мощность</h2>
      <p class="owner-note">
        Оценка спроса по журналу шлюза. Настроенный потолок пула не означает,
        что такая мощность доступна у поставщика.
      </p>
      <Show
        when={!dashboard.loading()}
        fallback={<OwnerLoading label="Загружаю пулы…" />}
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
          <Show
            when={selected()}
            fallback={
              <OwnerEmpty label="Нет включённых пулов с привязанными маршрутами моделей" />
            }
          >
            <div class="owner-form">
              <label>
                Пул и маршрут
                <select
                  value={selected()?.id}
                  onChange={(event) => select(event.currentTarget.value)}
                >
                  <For each={choices()}>
                    {(option) => (
                      <option value={option.id}>{option.label}</option>
                    )}
                  </For>
                </select>
              </label>
            </div>
            <Show
              when={!forecast.loading()}
              fallback={<OwnerLoading label="Считаю прогноз…" />}
            >
              <Show
                when={!forecast.error()}
                fallback={
                  <OwnerErrorView
                    error={forecast.error()!}
                    onRetry={forecast.refetch}
                  />
                }
              >
                <Show when={forecast.data()}>
                  {(data) => (
                    <div class="owner-stack">
                      <p class="owner-note">
                        {data().pool.provider} · {data().pool.models.join(', ')}{' '}
                        · Дни с данными: {data().days_with_facts} из{' '}
                        {data().window_days}
                        {data().scenario
                          ? ' · Неполная история: верхняя оценка относится к сценарию'
                          : ''}
                      </p>
                      <div class="owner-table-scroll">
                        <table class="owner-table">
                          <thead>
                            <tr>
                              <th scope="col">Ресурс</th>
                              <th scope="col">Наблюдаемый пик</th>
                              <th scope="col">Рекомендация</th>
                              <th scope="col">Верхняя оценка</th>
                              <th scope="col">Подтверждённо доступно</th>
                            </tr>
                          </thead>
                          <tbody>
                            <For each={data().resources}>
                              {(row) => (
                                <tr>
                                  <th scope="row">
                                    {RESOURCE_LABELS[row.resource] ??
                                      row.resource}
                                  </th>
                                  <td>{formatUnknown(row.observed_peak)}</td>
                                  <td>
                                    {formatUnknown(
                                      data().demand_minutes > 0
                                        ? row.recommended
                                        : null
                                    )}
                                  </td>
                                  <td>
                                    {formatUnknown(
                                      data().demand_minutes > 0
                                        ? row.recommended_upper
                                        : null
                                    )}
                                  </td>
                                  <td>{formatUnknown(row.available)}</td>
                                </tr>
                              )}
                            </For>
                          </tbody>
                        </table>
                      </div>
                    </div>
                  )}
                </Show>
              </Show>
            </Show>
          </Show>
        </Show>
      </Show>
    </section>
  );
}
