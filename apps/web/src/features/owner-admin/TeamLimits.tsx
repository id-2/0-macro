import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import { BotDailyLimitForm, BotDailyLimits } from './BotDailyLimits';
import type { OwnerReason, TeamLimitRow, TeamLimitsResponse } from './client';
import {
  type CommandDraft,
  CommandRunner,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';

const APP_LABELS: Record<string, string> = {
  mail: 'Почта',
  calendar: 'Календарь',
  passwords: 'Пароли',
  contacts: 'Контакты',
  chats: 'Чаты',
  agents: 'Агенты',
  storage: 'Диск',
  crm: 'CRM',
  tasks: 'Задачи',
  automations: 'Автоматизации',
  skills: 'Навыки',
  calls: 'Звонки',
  kb: 'База знаний',
  extensions: 'Плагины',
};

function parseOptInt(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const n = Number(trimmed);
  return Number.isFinite(n) && n >= 0 ? Math.round(n) : null;
}

function parseOptFloat(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const n = Number(trimmed);
  return Number.isFinite(n) && n >= 0 ? n : null;
}

/**
 * Federated workspace limits per team: seats, AI/API caps, storage GB,
 * routines, custom agents, mailboxes, API keys, and per-app access toggles.
 */
export function TeamLimits(props: { search: string }) {
  const owner = useOwnerAdmin();
  const [selectedTeamId, setSelectedTeamId] = createSignal<string | undefined>(
    undefined
  );

  const result = useOwnerQuery<TeamLimitsResponse>(
    () => `team_limits:${props.search.trim()}`,
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'team_limits', {
          ...(props.search.trim() ? { search: props.search.trim() } : {}),
          limit: 50,
        })
        .then((page) => {
          owner.setFreshness(
            `лимиты команд от ${new Date().toLocaleTimeString('ru-RU')}`
          );
          return page as TeamLimitsResponse;
        })
  );

  const teams = createMemo(() => result.data()?.teams ?? []);
  const availableApps = createMemo(
    () => result.data()?.available_apps ?? Object.keys(APP_LABELS)
  );
  const selectedTeam = createMemo<TeamLimitRow | undefined>(
    () => teams().find((t) => t.team_id === selectedTeamId()) ?? teams()[0]
  );

  const [maxMembers, setMaxMembers] = createSignal('');
  const [aiBudget, setAiBudget] = createSignal('');
  const [aiRu, setAiRu] = createSignal('');
  const [storageGb, setStorageGb] = createSignal('');
  const [maxRoutines, setMaxRoutines] = createSignal('');
  const [maxAgents, setMaxAgents] = createSignal('');
  const [maxMailboxes, setMaxMailboxes] = createSignal('');
  const [maxApiKeys, setMaxApiKeys] = createSignal('');
  const [fallbackFree, setFallbackFree] = createSignal(true);
  const [enabledApps, setEnabledApps] = createSignal<string[]>([]);
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');

  createEffect(() => {
    const team = selectedTeam();
    if (!team) return;
    setMaxMembers(
      team.limits.max_members != null ? String(team.limits.max_members) : ''
    );
    setAiBudget(
      team.limits.ai_budget_usd_month != null
        ? String(team.limits.ai_budget_usd_month)
        : ''
    );
    setAiRu(
      team.limits.ai_ru_limit_window != null
        ? String(team.limits.ai_ru_limit_window)
        : ''
    );
    setStorageGb(
      team.limits.storage_quota_gb != null
        ? String(team.limits.storage_quota_gb)
        : ''
    );
    setMaxRoutines(
      team.limits.max_active_routines != null
        ? String(team.limits.max_active_routines)
        : ''
    );
    setMaxAgents(
      team.limits.max_custom_agents != null
        ? String(team.limits.max_custom_agents)
        : ''
    );
    setMaxMailboxes(
      team.limits.max_mailboxes != null ? String(team.limits.max_mailboxes) : ''
    );
    setMaxApiKeys(
      team.limits.max_api_keys != null ? String(team.limits.max_api_keys) : ''
    );
    setFallbackFree(team.limits.fallback_to_free_pool);
    setEnabledApps([...team.limits.enabled_apps]);
  });

  const toggleApp = (slug: string) => {
    setEnabledApps((prev) =>
      prev.includes(slug)
        ? prev.filter((item) => item !== slug)
        : [...prev, slug]
    );
  };

  const saveDraft = createMemo<CommandDraft | undefined>(() => {
    const team = selectedTeam();
    if (!team) return undefined;
    return {
      label: `Сохранить лимиты для команды «${team.name}»`,
      supported: true,
      command: {
        command_id: '',
        reason: reason(),
        action: {
          kind: 'change',
          domain: 'team_limits',
          input: {
            action: 'upsert_team_limits',
            team_id: team.team_id,
            max_members: parseOptInt(maxMembers()),
            ai_budget_usd_month: parseOptFloat(aiBudget()),
            ai_ru_limit_window: parseOptFloat(aiRu()),
            storage_quota_gb: parseOptInt(storageGb()),
            max_active_routines: parseOptInt(maxRoutines()),
            max_custom_agents: parseOptInt(maxAgents()),
            max_mailboxes: parseOptInt(maxMailboxes()),
            max_api_keys: parseOptInt(maxApiKeys()),
            enabled_apps: enabledApps(),
            fallback_to_free_pool: fallbackFree(),
          },
        },
      },
    };
  });

  return (
    <section aria-label="Лимиты команд" class="owner-section">
      <h2>Лимиты команд (федеративные пространства)</h2>
      <p class="owner-note">
        Задавайте лимиты на каждую команду по отдельности: число мест, бюджет ИИ
        и API, квоту диска, автоматизации, агентов, почту, ключи и набор
        доступных приложений Rox. Пустое поле означает отсутствие жёсткого
        потолка.
      </p>

      <Show
        when={!result.loading()}
        fallback={<OwnerLoading label="Загружаю команды и лимиты…" />}
      >
        <Show
          when={!result.error()}
          fallback={
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          }
        >
          <Show when={result.data()?.bot_daily_limit}>
            {(limit) => (
              <BotDailyLimits
                limit={limit()}
                reason={reason()}
                onApplied={result.refetch}
              />
            )}
          </Show>
          <Show
            when={teams().length > 0}
            fallback={
              <OwnerEmpty label="Команд пока нет. Как только появится рабочее пространство, здесь можно будет задать его лимиты." />
            }
          >
            <div class="owner-split">
              <div class="owner-list" role="listbox" aria-label="Команды">
                <For each={teams()}>
                  {(team) => (
                    <button
                      type="button"
                      role="option"
                      aria-selected={selectedTeam()?.team_id === team.team_id}
                      class={`owner-row ${selectedTeam()?.team_id === team.team_id ? 'owner-row-selected' : ''}`}
                      onClick={() => setSelectedTeamId(team.team_id)}
                    >
                      <div style={{ 'font-weight': 600 }}>{team.name}</div>
                      <div class="owner-note">
                        Участников: {team.member_count}
                        {team.limits.max_members != null
                          ? ` / ${team.limits.max_members}`
                          : ''}{' '}
                        · приложений: {team.limits.enabled_apps.length}/
                        {availableApps().length}
                      </div>
                    </button>
                  )}
                </For>
              </div>

              <Show when={selectedTeam()}>
                {(team) => (
                  <div class="owner-card">
                    <div class="owner-card-head">
                      <div>
                        <h3>{team().name}</h3>
                        <div class="owner-note">
                          ID: <code>{team().team_id}</code> · участников сейчас:{' '}
                          <strong>{team().member_count}</strong>
                        </div>
                      </div>
                      <span
                        class={`owner-badge ${fallbackFree() ? 'owner-badge-free' : 'owner-badge-warn'}`}
                      >
                        {fallbackFree()
                          ? '↳ Fallback: Бесплатные модели'
                          : 'Стоп при лимите ИИ'}
                      </span>
                    </div>

                    <div class="owner-form owner-form-grid">
                      <label>
                        Макс. участников (мест)
                        <input
                          aria-label="Макс. участников"
                          type="number"
                          min="1"
                          placeholder="Без лимита"
                          value={maxMembers()}
                          onInput={(e) => setMaxMembers(e.currentTarget.value)}
                        />
                      </label>
                      <label>
                        Бюджет API / ИИ ($ в месяц)
                        <input
                          aria-label="Бюджет ИИ в месяц"
                          type="number"
                          min="0"
                          step="5"
                          placeholder="Без лимита"
                          value={aiBudget()}
                          onInput={(e) => setAiBudget(e.currentTarget.value)}
                        />
                      </label>
                      <label>
                        Лимит подписок на окно (RU)
                        <input
                          aria-label="Лимит RU на окно"
                          type="number"
                          min="0"
                          step="10"
                          placeholder="По пулу"
                          value={aiRu()}
                          onInput={(e) => setAiRu(e.currentTarget.value)}
                        />
                      </label>
                      <label>
                        Квота диска и БЗ (ГБ)
                        <input
                          aria-label="Квота диска ГБ"
                          type="number"
                          min="1"
                          step="10"
                          placeholder="По умолчанию (1000)"
                          value={storageGb()}
                          onInput={(e) => setStorageGb(e.currentTarget.value)}
                        />
                      </label>
                      <label>
                        Активных автоматизаций (Routines)
                        <input
                          aria-label="Макс. автоматизаций"
                          type="number"
                          min="0"
                          placeholder="10"
                          value={maxRoutines()}
                          onInput={(e) => setMaxRoutines(e.currentTarget.value)}
                        />
                      </label>
                      <label>
                        Кастомных агентов
                        <input
                          aria-label="Макс. агентов"
                          type="number"
                          min="0"
                          placeholder="Без лимита"
                          value={maxAgents()}
                          onInput={(e) => setMaxAgents(e.currentTarget.value)}
                        />
                      </label>
                      <label>
                        Почтовых ящиков
                        <input
                          aria-label="Макс. почтовых ящиков"
                          type="number"
                          min="0"
                          placeholder="Без лимита"
                          value={maxMailboxes()}
                          onInput={(e) =>
                            setMaxMailboxes(e.currentTarget.value)
                          }
                        />
                      </label>
                      <label>
                        API-ключей на команду
                        <input
                          aria-label="Макс. API-ключей"
                          type="number"
                          min="0"
                          placeholder="20"
                          value={maxApiKeys()}
                          onInput={(e) => setMaxApiKeys(e.currentTarget.value)}
                        />
                      </label>
                    </div>

                    <label class="owner-confirm">
                      <input
                        type="checkbox"
                        checked={fallbackFree()}
                        onChange={(e) =>
                          setFallbackFree(e.currentTarget.checked)
                        }
                      />
                      При исчерпании лимита ИИ переводить команду в пул
                      «Бесплатные модели»
                    </label>

                    <div style={{ 'margin-top': '12px' }}>
                      <strong>
                        Доступные приложения команды ({enabledApps().length})
                      </strong>
                      <div class="owner-app-grid">
                        <For each={availableApps()}>
                          {(slug) => (
                            <label class="owner-app-chip">
                              <input
                                type="checkbox"
                                checked={enabledApps().includes(slug)}
                                onChange={() => toggleApp(slug)}
                              />
                              <span>{APP_LABELS[slug] ?? slug}</span>
                            </label>
                          )}
                        </For>
                      </div>
                    </div>

                    <div class="owner-form" style={{ 'margin-top': '10px' }}>
                      <label>
                        Основание
                        <select
                          aria-label="Основание изменения лимитов команды"
                          value={reason()}
                          onChange={(e) =>
                            setReason(e.currentTarget.value as OwnerReason)
                          }
                        >
                          <option value="entitlement_change">
                            entitlement_change
                          </option>
                          <option value="policy_change">policy_change</option>
                          <option value="account_management">
                            account_management
                          </option>
                        </select>
                      </label>
                    </div>

                    <Show when={saveDraft()}>
                      {(draft) => (
                        <CommandRunner
                          draft={draft}
                          onApplied={result.refetch}
                        />
                      )}
                    </Show>

                    {/* A command of its own: saving the limits above leaves
                        the bots' limit alone. Keyed, so what was typed for
                        one team never lands on another. */}
                    <Show
                      keyed
                      when={result.data()?.bot_daily_limit && team().team_id}
                    >
                      {(teamId) => (
                        <div style={{ 'margin-top': '16px' }}>
                          <strong>Лимит «Боты» в день</strong>
                          <BotDailyLimitForm
                            whom={`для команды «${team().name}»`}
                            target={{ scope: 'team', team_id: teamId }}
                            micros={team().bot_daily_limit_micros ?? null}
                            inherited="общий лимит"
                            reason={reason()}
                            onApplied={result.refetch}
                          />
                        </div>
                      )}
                    </Show>
                  </div>
                )}
              </Show>
            </div>
          </Show>
        </Show>
      </Show>
    </section>
  );
}
