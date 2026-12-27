import { Button } from '@ui/components/Button';
import { createMemo, createSignal, For, Show } from 'solid-js';
import type { OwnerReason } from './client';
import { ReasonSelect } from './controls';
import { planName } from './labels';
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
import { PolicyBuilder } from './PolicyBuilder';
import {
  comparePolicies,
  describeRule,
  describeSubject,
  levelName,
  type PolicyDocument,
  type PolicyRule,
  reassignedPersonalRule,
  removedPersonalRules,
} from './policy-rules';
import { formatCount, OwnerNumber, OwnerSource, OwnerTime } from './present';

const MAX_CONFLICT_EXAMPLES = 10;

type PolicyConflict = {
  account_id?: string | null;
  plan_tier?: string;
  channel?: string;
  model?: string;
  policy_version?: number;
};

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
    /** Examples; the server stops at MAX_CONFLICT_EXAMPLES. */
    conflicts?: PolicyConflict[];
    targets?: Array<{ account_id?: string; channel?: string }>;
  } | null;
  limit?: number;
  offset?: number;
};

function RulesTable(props: {
  rules: PolicyRule[] | undefined;
  emptyLabel: string;
}) {
  return (
    <Show
      when={(props.rules ?? []).length > 0}
      fallback={<OwnerEmpty label={props.emptyLabel} />}
    >
      <div class="owner-table-scroll">
        <table class="owner-table">
          <thead>
            <tr>
              <th>Правило</th>
              <th>Уровень</th>
              <th>К кому относится</th>
              <th>Что задаёт</th>
            </tr>
          </thead>
          <tbody>
            <For each={props.rules ?? []}>
              {(rule) => (
                <tr>
                  <td>{rule.id ?? <OwnerUnknown label="без имени" />}</td>
                  <td>
                    {rule.level ? levelName(rule.level) : <OwnerUnknown />}
                  </td>
                  <td>{describeSubject(rule) ?? <OwnerUnknown />}</td>
                  <td>
                    <RuleEffects rule={rule} />
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
    </Show>
  );
}

function RuleEffects(props: { rule: PolicyRule }) {
  return (
    <For
      each={describeRule(props.rule)}
      fallback={<OwnerUnknown label="Эффект не указан" />}
    >
      {(effect) => <div>{effect}</div>}
    </For>
  );
}

/** Rule by rule difference between two versions of the policy. */
function PolicyDifference(props: {
  before: PolicyDocument;
  after: PolicyDocument;
  sameLabel: string;
}) {
  const difference = createMemo(() =>
    comparePolicies(props.before, props.after)
  );
  const rows = createMemo(() => [
    ...difference().added.map((rule) => ({
      kind: 'Добавлено',
      before: undefined,
      after: rule,
    })),
    ...difference().changed.map(({ before, after }) => ({
      kind: 'Изменено',
      before,
      after,
    })),
    ...difference().removed.map((rule) => ({
      kind: 'Убрано',
      before: rule,
      after: undefined,
    })),
  ]);
  return (
    <>
      <Show
        when={rows().length > 0}
        fallback={
          <Show when={!difference().otherParts}>
            <OwnerEmpty label={props.sameLabel} />
          </Show>
        }
      >
        <div class="owner-table-scroll">
          <table class="owner-table">
            <thead>
              <tr>
                <th>Правило</th>
                <th>Разница</th>
                <th>Было</th>
                <th>Станет</th>
              </tr>
            </thead>
            <tbody>
              <For each={rows()}>
                {(row) => (
                  <tr>
                    <td>{(row.after ?? row.before)?.id}</td>
                    <td>{row.kind}</td>
                    <td>
                      <Show when={row.before} fallback="Правила нет">
                        {(rule) => <RuleEffects rule={rule()} />}
                      </Show>
                    </td>
                    <td>
                      <Show when={row.after} fallback="Правила не будет">
                        {(rule) => <RuleEffects rule={rule()} />}
                      </Show>
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
      <Show when={difference().otherParts}>
        <p class="owner-note">
          Отличаются также модели, группы или часовой пояс. Их видно в режиме
          JSON.
        </p>
      </Show>
    </>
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
  /** What the unsaved edits started from. Absent: the editor shows the server. */
  const [base, setBase] = createSignal<{
    version: number;
    revision: number;
    document: PolicyDocument;
  }>();
  /** The last applied step. Kept here: a refetch remounts the step itself. */
  const [applied, setApplied] = createSignal<string>();

  const head = createMemo(() => result.data());
  const serverDraft = () => head()?.draft ?? undefined;
  const unsaved = () => base() !== undefined;
  const conflicts = () => head()?.comparison?.conflicts ?? [];
  const conflictCount = () =>
    conflicts().length >= MAX_CONFLICT_EXAMPLES
      ? `${MAX_CONFLICT_EXAMPLES} или больше`
      : formatCount(conflicts().length);
  const finish = (text: string) => {
    setBase(undefined);
    setApplied(text);
    result.refetch();
  };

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
    if (!unsaved())
      setBase({
        version: version(),
        revision: revision(),
        document: originalDocument(),
      });
    setApplied(undefined);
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
    const reassigned = reassignedPersonalRule(snapshot.document, policy);
    const removed = removedPersonalRules(snapshot.document, policy);
    return {
      label: 'Сохранить черновик',
      supported: reassigned === undefined,
      unsupportedReason:
        reassigned === undefined
          ? undefined
          : `У личного правила «${reassigned}» нельзя менять уровень и адресата. Уберите его и добавьте новое с другим идентификатором.`,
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
            ...(removed.length ? { remove_exceptions: removed } : {}),
          },
        },
      },
    };
  });

  const publishDraft = createMemo<CommandDraft>(() => ({
    label: 'Опубликовать черновик',
    supported: serverDraft() !== undefined && conflicts().length === 0,
    unsupportedReason: serverDraft()
      ? 'Сначала устраните противоречия: сервер не опубликует такой черновик'
      : 'Сначала сохраните черновик: публиковать пока нечего',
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
    <section aria-label="Правила" class="owner-section owner-stack">
      <h2>Правила доступа</h2>
      <p class="owner-note">
        Правила задают, какие модели доступны и какие пределы действуют для
        тарифов, групп, людей и ключей.
      </p>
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
          <ol class="owner-steps" aria-label="Как изменить правила">
            <li>
              <strong>1. Правка</strong>
              <span>
                {unsaved()
                  ? 'Есть несохранённые правки, они только в этом окне'
                  : 'Несохранённых правок нет'}
              </span>
            </li>
            <li>
              <strong>2. Проверка и сохранение</strong>
              <span>
                <Show
                  when={serverDraft()}
                  fallback="Сохранённого черновика нет"
                >
                  Черновик сохранён на сервере
                  <Show when={head()?.comparison}>
                    {(comparison) => (
                      <>
                        . Затронет аккаунтов:{' '}
                        <OwnerNumber value={comparison().affected_accounts} />,
                        противоречий: {conflictCount()}
                      </>
                    )}
                  </Show>
                </Show>
              </span>
            </li>
            <li>
              <strong>3. Публикация</strong>
              <span>
                Действует версия {head()?.current_version ?? <OwnerUnknown />}
                <OwnerSource value={`ревизия ${revision()}`} />
              </span>
            </li>
          </ol>
          <Show when={applied()}>
            {(message) => (
              <div role="status" class="owner-status">
                Применено и записано в журнал: {message()}
              </div>
            )}
          </Show>
          <Show when={conflicts().length > 0}>
            <h3>Противоречия в черновике</h3>
            <p class="owner-note">
              Пока они есть, черновик нельзя опубликовать. Показано примеров:{' '}
              {formatCount(conflicts().length)}.
            </p>
            <ul>
              <For each={conflicts()}>
                {(conflict) => (
                  <li>
                    Модель {conflict.model ?? <OwnerUnknown />}, канал{' '}
                    {conflict.channel ?? <OwnerUnknown />},{' '}
                    {conflict.account_id
                      ? `аккаунт ${conflict.account_id}`
                      : `тариф ${conflict.plan_tier ? planName(conflict.plan_tier) : 'не указан'}`}
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <h3>Действующие правила</h3>
          <RulesTable
            rules={head()?.live?.rules}
            emptyLabel="Правил пока нет"
          />
          <Show when={serverDraft()}>
            {(draft) => (
              <>
                <h3>Что изменит сохранённый черновик</h3>
                <PolicyDifference
                  before={head()?.live ?? {}}
                  after={draft()}
                  sameLabel="Черновик совпадает с действующими правилами"
                />
              </>
            )}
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
          <Show when={unsaved() && parsed()}>
            {(edited) => (
              <>
                <h4>Ваши правки</h4>
                <PolicyDifference
                  before={base()?.document ?? originalDocument()}
                  after={edited()}
                  sameLabel="Правки ничего не меняют"
                />
              </>
            )}
          </Show>
          <div class="owner-form owner-form-grid">
            <ReasonSelect value={reason()} onChange={setReason} />
          </div>
          <Show when={unsaved()}>
            <div class="owner-row-actions">
              <button
                type="button"
                class="owner-btn"
                onClick={() => {
                  setBase(undefined);
                  result.refetch();
                }}
              >
                Отказаться от правок и загрузить свежие правила
              </button>
            </div>
            <p class="owner-note">
              Если правила тем временем изменил другой администратор, сервер
              откажет в сохранении. Тогда скопируйте нужное в режиме JSON и
              загрузите свежие правила.
            </p>
          </Show>
          <Show when={!draftCommand()}>
            <p class="owner-note">
              Кнопка сохранения появится, когда вы что-нибудь измените.
            </p>
          </Show>
          <Show when={draftCommand()}>
            {(draft) => (
              <CommandRunner
                draft={draft}
                onApplied={() => finish('черновик сохранён.')}
              />
            )}
          </Show>
          <h3>Опубликовать</h3>
          <p class="owner-note">
            Публикуется сохранённый на сервере черновик, а не несохранённые
            изменения в редакторе.
          </p>
          <CommandRunner
            draft={publishDraft}
            onApplied={() => finish('черновик опубликован.')}
          />
          <h3>История версий</h3>
          <Show
            when={(head()?.history ?? []).length > 0}
            fallback={<OwnerEmpty label="Опубликованных версий ещё нет" />}
          >
            <div class="owner-stack">
              <For each={head()?.history ?? []}>
                {(entry) => (
                  <VersionCard
                    entry={entry}
                    live={head()?.live ?? {}}
                    currentVersion={head()?.current_version ?? 0}
                    revision={revision()}
                    reason={reason()}
                    onApplied={() =>
                      finish(`правила возвращены к версии ${entry.version}.`)
                    }
                  />
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Show>
    </section>
  );
}

function VersionCard(props: {
  live: PolicyDocument;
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
  const isCurrent = () => target() === props.currentVersion;
  return (
    <article class="owner-card owner-stack">
      <div class="owner-card-head">
        <h4>
          Версия {props.entry.version ?? <OwnerUnknown />}
          <Show when={isCurrent()}>
            {' '}
            <span class="owner-badge owner-badge-ok">Действует</span>
          </Show>
        </h4>
        <span class="owner-note">
          опубликована <OwnerTime value={props.entry.published_at} />
          <Show when={props.entry.rollback_of}>
            {(version) => <> · повторяет версию {formatCount(version())}</>}
          </Show>
        </span>
      </div>
      <Show when={target() > 0 && !isCurrent()}>
        <VersionDifference version={target()} live={props.live} />
      </Show>
      <CommandRunner draft={draft} onApplied={props.onApplied} compact />
    </article>
  );
}

/** What returning to an older version would change. */
function VersionDifference(props: { version: number; live: PolicyDocument }) {
  const owner = useOwnerAdmin();
  const [asked, setAsked] = createSignal(false);
  const old = useOwnerQuery<PolicyRead>(
    () => (asked() ? `policy:version:${props.version}` : undefined),
    async (ctx) =>
      (await owner.client().readDomain(ctx, owner.csrf() ?? '', 'policy', {
        version: props.version,
        limit: 1,
      })) as PolicyRead
  );
  return (
    <Show
      when={asked()}
      fallback={
        <button type="button" class="owner-btn" onClick={() => setAsked(true)}>
          Сравнить с действующей
        </button>
      }
    >
      <Show when={old.loading()}>
        <OwnerLoading label={`Загружаю версию ${props.version}…`} />
      </Show>
      <Show when={old.error()}>
        {(error) => <OwnerErrorView error={error()} onRetry={old.refetch} />}
      </Show>
      <Show when={old.data()?.live}>
        {(policy) => (
          <PolicyDifference
            before={props.live}
            after={policy()}
            sameLabel="Правила этой версии совпадают с действующими"
          />
        )}
      </Show>
    </Show>
  );
}
