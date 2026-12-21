import { Button } from '@ui/components/Button';
import { createMemo, createSignal, For, Show } from 'solid-js';
import {
  CommandRunner,
  OwnerEmpty,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
  type CommandDraft,
} from './OwnerAdmin';
import type { OwnerReason } from './client';

import {
  PolicyBuilder,
  type PolicyDocument,
  type PolicyRule,
} from './PolicyBuilder';

type PolicyRead = {
  version?: number;
  current_version?: number;
  revision?: number;
  live?: PolicyDocument | null;
  draft?: PolicyDocument | null;
  history?: Array<{
    version?: number;
    revision?: number;
    published_at?: string;
    rollback_of?: number | null;
    command_id?: string;
  }>;
  targets?: Array<{ account_id?: string; channel?: string }>;
  comparison?: {
    affected_accounts?: number;
    conflicts?: number;
    targets?: Array<{ account_id?: string; channel?: string }>;
  } | null;
  limit?: number;
  offset?: number;
};

function RulesTable(props: {
  rules: PolicyRule[] | undefined;
  caption: string;
}) {
  return (
    <Show
      when={(props.rules ?? []).length > 0}
      fallback={<OwnerEmpty label={`Пусто: ${props.caption} — правил нет`} />}
    >
      <table class="owner-table">
        <thead>
          <tr>
            <th>Правило</th>
            <th>Уровень</th>
            <th>Субъект</th>
            <th>Эффект</th>
          </tr>
        </thead>
        <tbody>
          <For each={props.rules ?? []}>
            {(rule) => (
              <tr>
                <td>
                  <code>{rule.id ?? '—'}</code>
                </td>
                <td>{rule.level ?? <OwnerUnknown />}</td>
                <td>{rule.account_id ?? rule.subject ?? <OwnerUnknown />}</td>
                <td>
                  {rule.access ??
                    (typeof rule.effect === 'string'
                      ? rule.effect
                      : undefined) ??
                    (rule.limits?.length ? (
                      `Ограничений: ${rule.limits.length}`
                    ) : (
                      <OwnerUnknown note="Нет явного эффекта доступа" />
                    ))}
                </td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </Show>
  );
}

/**
 * Policy rules (U3/U9 boundary): live rules, draft editing, impact
 * comparison, publish/rollback through preview + signed confirmation.
 * Editing a draft after confirmation starts a NEW command: the confirmed
 * preview is never silently extended.
 */
export function Limits() {
  const owner = useOwnerAdmin();
  const result = useOwnerQuery<PolicyRead>(
    () => 'policy:head',
    (ctx) =>
      owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'policy', { limit: 25 })
        .then((page) => page as PolicyRead)
  );
  const [reason, setReason] = createSignal<OwnerReason>('policy_change');
  const [draftText, setDraftText] = createSignal('');
  const [mode, setMode] = createSignal<'visual' | 'json'>('visual');
  const [base, setBase] = createSignal<{ version: number; revision: number }>();
  let lastSaved = false;

  const head = createMemo(() => result.data());
  const liveRules = createMemo(() => head()?.live?.rules);
  const draftRules = createMemo(() => head()?.draft?.rules);

  const version = createMemo(
    () => head()?.version ?? head()?.current_version ?? 0
  );
  const revision = createMemo(() => head()?.revision ?? 0);

  const originalDocument = createMemo(
    () => head()?.draft ?? head()?.live ?? { models: [], rules: [] }
  );
  const text = createMemo(() =>
    base() ? draftText() : JSON.stringify(originalDocument(), null, 2)
  );
  const parsed = createMemo(() => {
    try {
      const value: unknown = JSON.parse(text());
      if (
        !value ||
        typeof value !== 'object' ||
        Array.isArray(value) ||
        !('rules' in value) ||
        !Array.isArray(value.rules) ||
        !value.rules.every(
          (rule) => rule && typeof rule === 'object' && !Array.isArray(rule)
        )
      )
        return undefined;
      return value as PolicyDocument;
    } catch {
      return undefined;
    }
  });
  const editDocument = (value: string) => {
    if (!base() || lastSaved)
      setBase({ version: version(), revision: revision() });
    lastSaved = false;
    setDraftText(value);
  };

  // Do not rebase unsaved edits onto another admin's newer draft implicitly.
  const draftCommand = createMemo<CommandDraft | undefined>(() => {
    const snapshot = base();
    if (!snapshot) return undefined;
    const policy = parsed();
    if (!policy) {
      return {
        label: 'Сохранить черновик',
        supported: false,
        unsupportedReason:
          'Черновик — не JSON-объект с массивом правил: исправьте текст, ничего не отправлено.',
        command: {
          command_id: '',
          reason: reason(),
          action: { kind: 'issue_audit_export', filter: {} },
        },
      };
    }
    return {
      label: 'Сохранить черновик',
      supported: true,
      command: {
        command_id: '',
        reason: reason(),
        action: {
          kind: 'change',
          domain: 'policy',
          input: {
            action: 'draft',
            expected_version: snapshot.version,
            expected_revision: snapshot.revision,
            policy,
          },
        },
      },
    };
  });

  const publishDraft = createMemo<CommandDraft>(() => ({
    label: 'Опубликовать черновик',
    supported: head()?.draft !== null && head()?.draft !== undefined,
    unsupportedReason: 'Черновика нет: публиковать нечего',
    command: {
      command_id: '',
      reason: reason(),
      action: {
        kind: 'change',
        domain: 'policy',
        input: {
          action: 'publish',
          expected_version: head()?.current_version ?? 0,
          expected_revision: revision(),
        },
      },
    },
  }));

  return (
    <section aria-label="Правила" class="owner-section">
      <h2>Правила</h2>
      <Show
        when={!result.loading()}
        fallback={<OwnerLoading label="Загружаю правила…" />}
      >
        <Show
          when={!result.error()}
          fallback={
            <OwnerErrorView error={result.error()!} onRetry={result.refetch} />
          }
        >
          <dl class="owner-kv">
            <div>
              <dt>Версия</dt>
              <dd>{head()?.version ?? <OwnerUnknown />}</dd>
            </div>
            <div>
              <dt>Текущая версия</dt>
              <dd>{head()?.current_version ?? <OwnerUnknown />}</dd>
            </div>
            <div>
              <dt>Ревизия</dt>
              <dd>{head()?.revision ?? <OwnerUnknown />}</dd>
            </div>
          </dl>
          <h3>Действующие правила</h3>
          <RulesTable rules={liveRules()} caption="действующие правила" />
          <h3>Черновик</h3>
          <Show
            when={head()?.draft !== null && head()?.draft !== undefined}
            fallback={<OwnerEmpty label="Пусто: черновика нет" />}
          >
            <RulesTable rules={draftRules()} caption="черновик" />
            <Show when={head()?.comparison}>
              {(comparison) => (
                <dl class="owner-kv">
                  <div>
                    <dt>Затронуто учёток</dt>
                    <dd>
                      {comparison().affected_accounts ?? <OwnerUnknown />}
                    </dd>
                  </div>
                  <div>
                    <dt>Конфликты</dt>
                    <dd>{comparison().conflicts ?? <OwnerUnknown />}</dd>
                  </div>
                </dl>
              )}
            </Show>
          </Show>
          <h3>Изменить черновик</h3>
          <div
            class="owner-row-actions"
            role="group"
            aria-label="Способ редактирования правил"
          >
            <Button
              type="button"
              variant={mode() === 'visual' ? 'primary' : 'secondary'}
              size="sm"
              aria-pressed={mode() === 'visual'}
              onClick={() => setMode('visual')}
            >
              Конструктор
            </Button>
            <Button
              type="button"
              variant={mode() === 'json' ? 'primary' : 'secondary'}
              size="sm"
              aria-pressed={mode() === 'json'}
              onClick={() => setMode('json')}
            >
              Режим JSON
            </Button>
          </div>
          <Show
            when={mode() === 'visual'}
            fallback={
              <div class="owner-form">
                <label>
                  Политика (JSON)
                  <textarea
                    aria-label="Черновик политики в JSON"
                    rows={10}
                    value={text()}
                    onInput={(event) => editDocument(event.currentTarget.value)}
                  />
                </label>
              </div>
            }
          >
            <Show
              when={parsed()}
              fallback={
                <OwnerEmpty label="Конструктор недоступен, пока документ не исправлен в режиме JSON." />
              }
            >
              {(document) => (
                <PolicyBuilder
                  document={document()}
                  onEdit={(next) => editDocument(JSON.stringify(next, null, 2))}
                />
              )}
            </Show>
          </Show>
          <div class="owner-form">
            <label>
              Основание
              <select
                aria-label="Основание команды"
                value={reason()}
                onChange={(event) =>
                  setReason(event.currentTarget.value as OwnerReason)
                }
              >
                <option value="policy_change">policy_change</option>
                <option value="entitlement_change">entitlement_change</option>
                <option value="security_review">security_review</option>
                <option value="access_review">access_review</option>
              </select>
            </label>
          </div>
          <Show when={draftCommand()}>
            {(draft) => (
              <CommandRunner
                draft={draft}
                onApplied={() => {
                  lastSaved = true;
                  result.refetch();
                }}
              />
            )}
          </Show>
          <h3>Опубликовать</h3>
          <p class="owner-note">
            Публикуется сохранённый на сервере черновик, а не несохранённые
            изменения в редакторе.
          </p>
          <CommandRunner draft={publishDraft} onApplied={result.refetch} />
          <h3>История версий</h3>
          <Show
            when={(head()?.history ?? []).length > 0}
            fallback={<OwnerEmpty label="Пусто: истории версий нет" />}
          >
            <table class="owner-table">
              <thead>
                <tr>
                  <th>Версия</th>
                  <th>Ревизия</th>
                  <th>Опубликована</th>
                  <th>Откат</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                <For each={head()?.history ?? []}>
                  {(entry) => (
                    <RollbackRow
                      entry={entry}
                      currentVersion={head()?.current_version ?? 0}
                      revision={revision()}
                      reason={reason()}
                      onApplied={result.refetch}
                    />
                  )}
                </For>
              </tbody>
            </table>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

function RollbackRow(props: {
  entry: {
    version?: number;
    revision?: number;
    published_at?: string;
    rollback_of?: number | null;
    command_id?: string;
  };
  currentVersion: number;
  revision: number;
  reason: OwnerReason;
  onApplied: () => void;
}) {
  const target = () => props.entry.version ?? 0;
  const draft = createMemo<CommandDraft>(() => ({
    label: `Откатить к ${target()}`,
    supported: target() > 0 && target() !== props.currentVersion,
    unsupportedReason:
      target() === props.currentVersion
        ? 'Это уже текущая версия'
        : 'Версия неизвестна',
    command: {
      command_id: '',
      reason: props.reason,
      action: {
        kind: 'change',
        domain: 'policy',
        input: {
          action: 'rollback',
          expected_version: props.currentVersion,
          expected_revision: props.revision,
          version: target(),
        },
      },
    },
  }));
  return (
    <tr>
      <td>{props.entry.version ?? <OwnerUnknown />}</td>
      <td>{props.entry.revision ?? <OwnerUnknown />}</td>
      <td>{props.entry.published_at ?? <OwnerUnknown />}</td>
      <td>{props.entry.rollback_of ?? '—'}</td>
      <td>
        <CommandRunner draft={draft} onApplied={props.onApplied} compact />
      </td>
    </tr>
  );
}
