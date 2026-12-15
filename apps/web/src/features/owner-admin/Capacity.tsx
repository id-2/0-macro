import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  formatUnknown,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

type ForecastPool = {
  provider?: string;
  models?: string[];
  available?: number | null;
  required?: number | null;
  deficit?: number | null;
  coverage_pct?: number | null;
  completeness?: number | null;
  basis?: string;
  routes?: Array<{
    route?: string;
    pool?: string;
    available?: number | null;
    price_known?: boolean;
  }>;
};

type Forecast = {
  pools?: ForecastPool[];
  subscriber?: unknown;
  free?: unknown;
  largest_route_loss?: unknown;
  generated_at?: string;
};

/**
 * Capacity forecast (U11 read side). Every demand number without an evidence
 * basis renders as unknown, never as zero: an unfounded forecast must not
 * look like spare capacity.
 */
export function Capacity() {
  const owner = useOwnerAdmin();
  const [provider, setProvider] = createSignal('');
  const [models, setModels] = createSignal('');
  const [applied, setApplied] = createSignal<{ provider: string; models: string[] } | null>(
    null
  );

  const query = createMemo(() => {
    const current = applied();
    if (!current) return undefined;
    return {
      view: 'forecast',
      provider: current.provider,
      models: current.models,
    } satisfies Record<string, unknown>;
  });

  const result = useOwnerQuery<Forecast>(
    () => (query() ? `capacity:${JSON.stringify(query())}` : undefined),
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'capacity', query()!)
        .then((forecast) => forecast as Forecast)
  );

  const apply = () => {
    const list = models()
      .split(',')
      .map((name) => name.trim())
      .filter((name) => name.length > 0);
    if (!provider().trim() || list.length === 0) return;
    setApplied({ provider: provider().trim(), models: list });
  };

  return (
    <section aria-label="Мощность" class="owner-section">
      <h2>Мощность</h2>
      <div class="owner-form">
        <label>
          Поставщик
          <input
            aria-label="Поставщик"
            value={provider()}
            onInput={(event) => setProvider(event.currentTarget.value)}
          />
        </label>
        <label>
          Модели (через запятую)
          <input
            aria-label="Модели"
            value={models()}
            onInput={(event) => setModels(event.currentTarget.value)}
          />
        </label>
        <div class="owner-row-actions">
          <button type="button" class="owner-btn owner-btn-primary" onClick={apply}>
            Посчитать прогноз
          </button>
        </div>
      </div>
      <Show
        when={applied() !== null}
        fallback={<OwnerEmpty label="Укажите поставщика и модели, чтобы посчитать прогноз" />}
      >
        <Show when={!result.loading()} fallback={<OwnerLoading label="Считаю прогноз…" />}>
          <Show
            when={!result.error()}
            fallback={<OwnerErrorView error={result.error()!} onRetry={result.refetch} />}
          >
            <Show
              when={(result.data()?.pools ?? []).length > 0}
              fallback={
                <OwnerEmpty label="Пусто: прогноз не вернул пулы — проверьте поставщика и модели" />
              }
            >
              <For each={result.data()?.pools ?? []}>
                {(pool) => (
                  <div class="owner-preview">
                    <div class="owner-preview-title">
                      {pool.provider ?? <OwnerUnknown />} ·{' '}
                      {(pool.models ?? []).join(', ') || '—'}
                    </div>
                    <dl class="owner-kv">
                      <div>
                        <dt>Доступно</dt>
                        <dd>
                          {pool.available === null || pool.available === undefined ? (
                            <OwnerUnknown note="Нет основания для оценки — доступность неизвестна, не ноль" />
                          ) : (
                            pool.available
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>Требуется</dt>
                        <dd>
                          {pool.required === null || pool.required === undefined ? (
                            <OwnerUnknown note="Спрос не оценён — потребность неизвестна, не ноль" />
                          ) : (
                            pool.required
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>Дефицит</dt>
                        <dd>
                          {pool.deficit === null || pool.deficit === undefined ? (
                            <OwnerUnknown note="Дефицит не посчитан" />
                          ) : (
                            pool.deficit
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>Покрытие, %</dt>
                        <dd>
                          {pool.coverage_pct === null || pool.coverage_pct === undefined ? (
                            <OwnerUnknown note="Покрытие неизвестно" />
                          ) : (
                            pool.coverage_pct
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>Основание</dt>
                        <dd>{pool.basis ?? <OwnerUnknown />}</dd>
                      </div>
                      <div>
                        <dt>Полнота данных</dt>
                        <dd>{formatUnknown(pool.completeness)}</dd>
                      </div>
                    </dl>
                  </div>
                )}
              </For>
            </Show>
          </Show>
        </Show>
      </Show>
    </section>
  );
}
