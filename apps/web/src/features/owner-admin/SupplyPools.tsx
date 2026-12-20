import { createMemo, createSignal, For, Show } from 'solid-js';
import type {
  OwnerReason,
  SupplyDashboard,
  SupplyPoolRow,
  UpstreamSourceRow,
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

const PROVIDER_OPTIONS = [
  {
    value: 'openai_api',
    label: 'OpenAI API (ключ)',
    kind: 'api_key',
    defaultPool: 'pool_paid_api',
  },
  {
    value: 'anthropic_api',
    label: 'Anthropic API (ключ)',
    kind: 'api_key',
    defaultPool: 'pool_paid_api',
  },
  {
    value: 'gemini_api',
    label: 'Google Gemini API (ключ)',
    kind: 'api_key',
    defaultPool: 'pool_paid_api',
  },
  {
    value: 'claude_max',
    label: 'Claude Max (подписка)',
    kind: 'subscription',
    defaultPool: 'pool_claude_max',
  },
  {
    value: 'chatgpt_pro_200',
    label: 'ChatGPT Pro $200 (подписка)',
    kind: 'subscription',
    defaultPool: 'pool_chatgpt_pro',
  },
  {
    value: 'google_ultra',
    label: 'Google AI Ultra (подписка)',
    kind: 'subscription',
    defaultPool: 'pool_google_ultra',
  },
  {
    value: 'opencode_go',
    label: 'OpenCode Go (подписка)',
    kind: 'subscription',
    defaultPool: 'pool_opencode_go',
  },
  {
    value: 'openrouter_free',
    label: 'OpenRouter :free (бесплатный fallback)',
    kind: 'free_upstream',
    defaultPool: 'pool_free_models',
  },
  {
    value: 'gemini_free',
    label: 'Gemini Free Tier (бесплатный fallback)',
    kind: 'free_upstream',
    defaultPool: 'pool_free_models',
  },
  {
    value: 'custom_openai',
    label: 'Custom OpenAI-compatible',
    kind: 'api_key',
    defaultPool: 'pool_paid_api',
  },
] as const;

export function formatPoolAmount(unit: string, value: number): string {
  if (unit === 'usd') return `$${value.toFixed(2)}`;
  const rounded = Number.isInteger(value) ? String(value) : value.toFixed(1);
  return `${rounded} ${unit.toUpperCase()}`;
}

export function overcommitBadgeClass(state: string): string {
  if (state === 'guaranteed') return 'owner-badge owner-badge-ok';
  if (state === 'pooled_ok') return 'owner-badge owner-badge-warn';
  return 'owner-badge owner-badge-danger';
}

/**
 * Supply & Pools manager: connects paid API keys with hard caps, subscription
 * accounts (Google AI Ultra, ChatGPT Pro $200, Claude Max, OpenCode Go) in
 * pooled overcommit mode, and the dedicated Free Models fallback pool.
 */
export function SupplyPools(props: { search: string }) {
  const owner = useOwnerAdmin();
  const dashboard = useOwnerQuery<SupplyDashboard>(
    () => 'supply:dashboard',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'supply', { view: 'dashboard' })
        .then((page) => {
          owner.setFreshness(`пулы от ${new Date().toLocaleTimeString()}`);
          return page as SupplyDashboard;
        })
  );

  const [provider, setProvider] = createSignal<string>('anthropic_api');
  const [poolId, setPoolId] = createSignal<string>('pool_paid_api');
  const [displayName, setDisplayName] = createSignal<string>('');
  const [secretInput, setSecretInput] = createSignal<string>('');
  const [modelsText, setModelsText] = createSignal<string>(
    'claude-sonnet-4, claude-haiku-3.5'
  );
  const [hardCap, setHardCap] = createSignal<string>('50');
  const [maxConc, setMaxConc] = createSignal<string>('2');
  const [reason, setReason] = createSignal<OwnerReason>('policy_change');
  const [pendingAction, setPendingAction] = createSignal<
    CommandDraft | undefined
  >(undefined);

  const selectedProviderMeta = createMemo(
    () =>
      PROVIDER_OPTIONS.find((item) => item.value === provider()) ??
      PROVIDER_OPTIONS[0]
  );

  const pools = createMemo(() => dashboard.data()?.pools ?? []);
  const freePool = createMemo(() =>
    pools().find((p) => p.pool_role === 'fallback_free')
  );
  const primaryPools = createMemo(() => {
    const q = props.search.trim().toLowerCase();
    return pools()
      .filter((p) => p.pool_role === 'primary')
      .filter(
        (p) =>
          !q ||
          p.name.toLowerCase().includes(q) ||
          p.pool_id.toLowerCase().includes(q) ||
          p.sources.some((s) => s.display_name.toLowerCase().includes(q))
      );
  });

  const upsertDraft = createMemo<CommandDraft | undefined>(() => {
    const name = displayName().trim();
    const capNum = Number(hardCap());
    const concNum = Number(maxConc());
    if (
      !name ||
      !Number.isFinite(capNum) ||
      capNum < 0 ||
      !Number.isFinite(concNum) ||
      concNum < 1
    ) {
      return undefined;
    }
    const meta = selectedProviderMeta();
    const models = modelsText()
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
    return {
      label: `Подключить источник «${name}»`,
      supported: true,
      command: {
        command_id: '',
        reason: reason(),
        action: {
          kind: 'change',
          domain: 'supply',
          input: {
            action: 'upsert_source',
            pool_id: poolId(),
            provider: meta.value,
            source_kind: meta.kind,
            display_name: name,
            ...(secretInput().trim()
              ? { secret_input: secretInput().trim() }
              : {}),
            models,
            hard_cap_amount: capNum,
            max_concurrency: Math.round(concNum),
          },
        },
      },
    };
  });

  const queueSourceStatus = (
    source: UpstreamSourceRow,
    nextStatus: 'healthy' | 'paused' | 'cooldown'
  ) => {
    const observed =
      nextStatus === 'cooldown'
        ? Math.max(
            source.used_in_window,
            Math.round(source.hard_cap_amount * 0.8)
          )
        : undefined;
    setPendingAction({
      label:
        nextStatus === 'cooldown'
          ? `Перевести «${source.display_name}» в 429 cooldown`
          : nextStatus === 'paused'
            ? `Поставить «${source.display_name}» на паузу`
            : `Восстановить «${source.display_name}»`,
      supported: true,
      command: {
        command_id: '',
        reason: 'incident_response',
        action: {
          kind: 'change',
          domain: 'supply',
          input: {
            action: 'set_source_status',
            source_id: source.source_id,
            status: nextStatus,
            ...(nextStatus === 'cooldown'
              ? { cooldown_minutes: 45, observed_cap_amount: observed }
              : {}),
          },
        },
      },
    });
  };

  const queueToggleFallback = (pool: SupplyPoolRow) => {
    const nextFallback = pool.fallback_pool_id
      ? null
      : (dashboard.data()?.free_fallback_pool_id ?? 'pool_free_models');
    setPendingAction({
      label: nextFallback
        ? `Включить fallback на «Бесплатные модели» для ${pool.name}`
        : `Отключить fallback на «Бесплатные модели» для ${pool.name}`,
      supported: true,
      command: {
        command_id: '',
        reason: 'policy_change',
        action: {
          kind: 'change',
          domain: 'supply',
          input: {
            action: 'upsert_pool',
            pool_id: pool.pool_id,
            name: pool.name,
            pool_role: pool.pool_role,
            pool_kind: pool.pool_kind,
            unit: pool.unit,
            window_kind: pool.window_kind,
            routing_strategy: pool.routing_strategy,
            target_overcommit_pct: pool.target_overcommit_pct,
            safe_buffer_pct: pool.safe_buffer_pct,
            fallback_pool_id: nextFallback,
            fallback_on_user_quota: pool.fallback_on_user_quota,
            fallback_on_pool_exhausted: pool.fallback_on_pool_exhausted,
            fallback_on_429: pool.fallback_on_429,
            enabled: pool.enabled,
          },
        },
      },
    });
  };

  const handleProviderChange = (nextProvider: string) => {
    setProvider(nextProvider);
    const meta = PROVIDER_OPTIONS.find((item) => item.value === nextProvider);
    if (meta) setPoolId(meta.defaultPool);
  };

  return (
    <section aria-label="Источники и пулы" class="owner-section">
      <h2>Источники и пулы</h2>
      <p class="owner-note">
        Подключайте API-ключи (OpenAI, Anthropic, Gemini) с жёстким хардкапом,
        подписки (Claude Max, ChatGPT Pro $200, Google AI Ultra, OpenCode Go) в
        общий пул с овербукингом и управляйте отдельным пулом бесплатных моделей
        для fallback. Исходный секрет маскируется на сервере и никогда не
        возвращается в интерфейс.
      </p>

      <Show
        when={!dashboard.loading()}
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
          {/* Dedicated Free Models Fallback Pool */}
          <Show when={freePool()}>
            {(fp) => (
              <div
                class="owner-card owner-card-free"
                style={{ 'margin-bottom': '12px' }}
              >
                <div class="owner-card-head">
                  <div>
                    <h3>{fp().name}</h3>
                    <div class="owner-note">
                      Выделенный пул резерва · {fp().soft_rpm_per_user ?? 12}{' '}
                      RPM/юзер · переключений за 24ч:{' '}
                      {dashboard.data()?.total_fallback_requests_24h ?? 0}
                    </div>
                  </div>
                  <span class="owner-badge owner-badge-free">
                    Fallback Pool
                  </span>
                </div>
                <Show
                  when={fp().sources.length > 0}
                  fallback={
                    <OwnerEmpty label="В пуле бесплатных моделей пока нет источников — добавьте OpenRouter :free или Gemini Free ниже." />
                  }
                >
                  <table class="owner-table">
                    <thead>
                      <tr>
                        <th>Источник</th>
                        <th>Модели</th>
                        <th>Приоритет</th>
                        <th>Статус</th>
                        <th>Действия</th>
                      </tr>
                    </thead>
                    <tbody>
                      <For each={fp().sources}>
                        {(src) => (
                          <tr>
                            <td>{src.display_name}</td>
                            <td>
                              <code>{src.models.join(', ') || '—'}</code>
                            </td>
                            <td>#{src.priority}</td>
                            <td>{src.status}</td>
                            <td>
                              <button
                                type="button"
                                class="owner-btn"
                                onClick={() =>
                                  queueSourceStatus(
                                    src,
                                    src.status === 'paused'
                                      ? 'healthy'
                                      : 'paused'
                                  )
                                }
                              >
                                {src.status === 'paused' ? 'Включить' : 'Пауза'}
                              </button>
                            </td>
                          </tr>
                        )}
                      </For>
                    </tbody>
                  </table>
                </Show>
              </div>
            )}
          </Show>

          {/* Pending status/pool command runner */}
          <Show when={pendingAction()}>
            {(draft) => (
              <div class="owner-card" style={{ 'margin-bottom': '12px' }}>
                <div class="owner-card-head">
                  <strong>Подтверждение действия над пулом/источником</strong>
                  <button
                    type="button"
                    class="owner-btn"
                    onClick={() => setPendingAction(undefined)}
                  >
                    Скрыть
                  </button>
                </div>
                <CommandRunner
                  draft={draft}
                  onApplied={() => {
                    setPendingAction(undefined);
                    dashboard.refetch();
                  }}
                />
              </div>
            )}
          </Show>

          {/* Primary Pools */}
          <Show
            when={primaryPools().length > 0}
            fallback={<OwnerEmpty label="Пусто: пулы мощности не найдены" />}
          >
            <For each={primaryPools()}>
              {(pool) => (
                <div class="owner-card" style={{ 'margin-bottom': '12px' }}>
                  <div class="owner-card-head">
                    <div>
                      <h3>{pool.name}</h3>
                      <div class="owner-note">
                        Окно: {pool.window_kind} · буфер: {pool.safe_buffer_pct}
                        % · эфф. ёмкость:{' '}
                        <code>
                          {formatPoolAmount(
                            pool.unit,
                            pool.capacity.effective_cap
                          )}
                        </code>{' '}
                        · остаток:{' '}
                        <code>
                          {formatPoolAmount(pool.unit, pool.capacity.remaining)}
                        </code>
                      </div>
                    </div>
                    <div class="owner-row-actions" style={{ 'margin-top': 0 }}>
                      <span
                        class={overcommitBadgeClass(
                          pool.capacity.overcommit_state
                        )}
                      >
                        Овербукинг {pool.capacity.overcommit_pct}% (цель ≤
                        {pool.target_overcommit_pct}%)
                      </span>
                      <button
                        type="button"
                        class="owner-btn"
                        onClick={() => queueToggleFallback(pool)}
                      >
                        {pool.fallback_pool_id
                          ? 'Fallback → Free: ВКЛ'
                          : 'Fallback → Free: ВЫКЛ'}
                      </button>
                    </div>
                  </div>
                  <Show
                    when={pool.sources.length > 0}
                    fallback={
                      <OwnerEmpty
                        label={`В пуле «${pool.name}» пока нет подключённых ключей или подписок.`}
                      />
                    }
                  >
                    <table class="owner-table">
                      <thead>
                        <tr>
                          <th>Источник</th>
                          <th>Маска / OAuth</th>
                          <th>Модели</th>
                          <th>Хардкап / Расход</th>
                          <th>Concurrency</th>
                          <th>Статус</th>
                          <th>Управление</th>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={pool.sources}>
                          {(src) => (
                            <tr>
                              <td>{src.display_name}</td>
                              <td>
                                <code>{src.secret_hint}</code>
                              </td>
                              <td>{src.models.join(', ') || '—'}</td>
                              <td>
                                <code>
                                  {formatPoolAmount(
                                    pool.unit,
                                    src.used_in_window
                                  )}{' '}
                                  /{' '}
                                  {formatPoolAmount(
                                    pool.unit,
                                    src.observed_cap_amount ??
                                      src.hard_cap_amount
                                  )}
                                </code>
                              </td>
                              <td>{src.max_concurrency}</td>
                              <td>{src.status}</td>
                              <td
                                class="owner-row-actions"
                                style={{ 'margin-top': 0 }}
                              >
                                <Show when={src.source_kind === 'subscription'}>
                                  <button
                                    type="button"
                                    class="owner-btn"
                                    onClick={() =>
                                      queueSourceStatus(
                                        src,
                                        src.status === 'cooldown'
                                          ? 'healthy'
                                          : 'cooldown'
                                      )
                                    }
                                  >
                                    {src.status === 'cooldown'
                                      ? 'Снять 429'
                                      : '429 Cooldown'}
                                  </button>
                                </Show>
                                <button
                                  type="button"
                                  class="owner-btn"
                                  onClick={() =>
                                    queueSourceStatus(
                                      src,
                                      src.status === 'paused'
                                        ? 'healthy'
                                        : 'paused'
                                    )
                                  }
                                >
                                  {src.status === 'paused'
                                    ? 'Включить'
                                    : 'Пауза'}
                                </button>
                              </td>
                            </tr>
                          )}
                        </For>
                      </tbody>
                    </table>
                  </Show>
                </div>
              )}
            </For>
          </Show>

          {/* Add API key / Subscription / Free model source form */}
          <div class="owner-card">
            <h3>Подключить API-ключ, подписку или бесплатную модель</h3>
            <div class="owner-form owner-form-grid">
              <label>
                Провайдер / тип
                <select
                  aria-label="Провайдер источника"
                  value={provider()}
                  onChange={(e) => handleProviderChange(e.currentTarget.value)}
                >
                  <For each={PROVIDER_OPTIONS}>
                    {(opt) => <option value={opt.value}>{opt.label}</option>}
                  </For>
                </select>
              </label>
              <label>
                Целевой пул
                <select
                  aria-label="Целевой пул"
                  value={poolId()}
                  onChange={(e) => setPoolId(e.currentTarget.value)}
                >
                  <For each={pools()}>
                    {(p) => <option value={p.pool_id}>{p.name}</option>}
                  </For>
                </select>
              </label>
              <label>
                Название источника
                <input
                  aria-label="Название источника"
                  placeholder="Напр., Anthropic Prod Key или Claude Max #1"
                  value={displayName()}
                  onInput={(e) => setDisplayName(e.currentTarget.value)}
                />
              </label>
              <label>
                API-ключ или OAuth-метка (маскируется сервером)
                <input
                  aria-label="Ключ или OAuth"
                  type="password"
                  placeholder="sk-... или oauth:main"
                  value={secretInput()}
                  onInput={(e) => setSecretInput(e.currentTarget.value)}
                />
              </label>
              <label>
                Жёсткий хардкап (USD для API / RU для подписки)
                <input
                  aria-label="Хардкап источника"
                  type="number"
                  min="0"
                  step="5"
                  value={hardCap()}
                  onInput={(e) => setHardCap(e.currentTarget.value)}
                />
              </label>
              <label>
                Макс. параллельность (concurrency)
                <input
                  aria-label="Макс. параллельность"
                  type="number"
                  min="1"
                  max="200"
                  value={maxConc()}
                  onInput={(e) => setMaxConc(e.currentTarget.value)}
                />
              </label>
              <label>
                Модели (через запятую)
                <input
                  aria-label="Модели источника"
                  value={modelsText()}
                  onInput={(e) => setModelsText(e.currentTarget.value)}
                />
              </label>
              <label>
                Основание
                <select
                  aria-label="Основание добавления источника"
                  value={reason()}
                  onChange={(e) =>
                    setReason(e.currentTarget.value as OwnerReason)
                  }
                >
                  <option value="policy_change">policy_change</option>
                  <option value="entitlement_change">entitlement_change</option>
                  <option value="account_management">account_management</option>
                </select>
              </label>
            </div>
            <Show when={upsertDraft()}>
              {(draft) => (
                <CommandRunner
                  draft={draft}
                  onApplied={() => {
                    setDisplayName('');
                    setSecretInput('');
                    dashboard.refetch();
                  }}
                />
              )}
            </Show>
          </div>
        </Show>
      </Show>
    </section>
  );
}
