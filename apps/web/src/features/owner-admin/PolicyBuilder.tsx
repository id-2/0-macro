import { Button } from '@ui/components/Button';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { OwnerEmpty } from './OwnerAdmin';

const LEVELS = [
  ['base', 'Базовый'],
  ['plan', 'Тариф'],
  ['type', 'Тип'],
  ['category', 'Категория'],
  ['group', 'Группа'],
  ['account', 'Аккаунт'],
  ['user', 'Пользователь'],
  ['key', 'Ключ'],
] as const;
const ACCESS = [
  ['', 'Не менять доступ'],
  ['deny', 'Запретить'],
  ['free', 'Бесплатный'],
  ['included', 'Входит в тариф'],
  ['paid', 'Платный'],
] as const;
const SCOPES = [
  ['channel', 'Канал'],
  ['account', 'Аккаунт'],
  ['profile', 'Профиль'],
  ['key', 'Ключ'],
  ['team', 'Команда'],
  ['workspace', 'Рабочее пространство'],
  ['model', 'Модель'],
] as const;
const PERIODS = [
  ['concurrent', 'Одновременно'],
  ['minute', 'Минута'],
  ['5h', '5 часов'],
  ['day', 'День'],
  ['week', 'Неделя'],
  ['month', 'Месяц'],
] as const;
const METRICS = [
  ['requests', 'Запросы'],
  ['tokens', 'Токены'],
  ['budgetMicroUsd', 'Бюджет в микро-USD'],
] as const;
const IDENTIFIER = /^[A-Za-z0-9_.:/-]{1,128}$/;
const UUID = /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/;

type RuleLimit = {
  scope?: string;
  id?: string | null;
  period: string;
  metric: string;
  value: number | string;
  [name: string]: unknown;
};
export type PolicyRule = {
  id?: string;
  level?: string;
  subject?: string;
  account_id?: string | null;
  access?: string | null;
  channel?: string | null;
  priority?: number;
  mandatory?: boolean;
  limits?: RuleLimit[];
  [name: string]: unknown;
};
export type PolicyDocument = { rules?: PolicyRule[]; [name: string]: unknown };

export function PolicyBuilder(props: {
  document: PolicyDocument;
  onEdit: (document: PolicyDocument) => void;
}) {
  const [selection, setSelection] = createSignal<{
    index: number;
    rule: PolicyRule;
  }>();
  const rules = () => props.document.rules ?? [];
  let editRegion!: HTMLElement;
  let returnFocus: HTMLElement | undefined;
  const open = (index: number, rule: PolicyRule, trigger: HTMLElement) => {
    returnFocus = trigger;
    setSelection({ index, rule });
    editRegion.focus();
  };
  const close = () => {
    setSelection(undefined);
    returnFocus?.focus();
    returnFocus = undefined;
  };
  return (
    <div class="owner-stack">
      <p class="owner-note">
        Изменения в конструкторе остаются в локальном черновике. Сохранение
        отправляет весь документ на проверку сервера. Сложные условия, модели и
        группы можно править в JSON; конструктор сохраняет их без изменений.
      </p>
      <Show
        when={rules().length}
        fallback={
          <OwnerEmpty label="В редактируемой политике пока нет правил." />
        }
      >
        <ul class="owner-editor-list">
          <For each={rules()}>
            {(rule, index) => (
              <li>
                <div>
                  <strong>{rule.id ?? 'Без идентификатора'}</strong>
                  <div class="owner-note">
                    {LEVELS.find(([value]) => value === rule.level)?.[1] ??
                      rule.level}{' '}
                    · {rule.subject} · ограничений: {rule.limits?.length ?? 0}
                  </div>
                </div>
                <div class="owner-row-actions owner-actions-inline">
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    aria-label={`Изменить правило ${rule.id ?? index() + 1}`}
                    onClick={(event) =>
                      open(index(), rule, event.currentTarget)
                    }
                  >
                    Изменить
                  </Button>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    aria-label={`Убрать правило ${rule.id ?? index() + 1} из черновика`}
                    onClick={() => {
                      close();
                      props.onEdit({
                        ...props.document,
                        rules: rules().filter((_, i) => i !== index()),
                      });
                    }}
                  >
                    Убрать
                  </Button>
                </div>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <div>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={(event) =>
            open(
              rules().length,
              { level: 'plan', limits: [] },
              event.currentTarget
            )
          }
        >
          Добавить правило
        </Button>
      </div>
      <Show when={selection()} keyed>
        {(selected) => (
          <section
            class="owner-card"
            tabIndex={-1}
            ref={editRegion}
            aria-label="Редактор одного правила"
          >
            <RuleEditor
              initial={selected.rule}
              rules={rules()}
              index={selected.index}
              onCancel={close}
              onSave={(rule) => {
                const next = rules().slice();
                next[selected.index] = rule;
                props.onEdit({ ...props.document, rules: next });
                close();
              }}
            />
          </section>
        )}
      </Show>
    </div>
  );
}

function RuleEditor(props: {
  initial: PolicyRule;
  rules: PolicyRule[];
  index: number;
  onCancel: () => void;
  onSave: (rule: PolicyRule) => void;
}) {
  const [rule, setRule] = createSignal(props.initial);
  const [limits, setLimits] = createSignal(
    (props.initial.limits ?? []).map((limit) => ({ limit, key: {} }))
  );
  const patch = (value: Partial<PolicyRule>) =>
    setRule((previous) => ({ ...previous, ...value }));
  const updateLimit = (index: number, patch: Partial<RuleLimit>) => {
    setLimits((previous) =>
      previous.map((row, i) =>
        i === index ? { ...row, limit: { ...row.limit, ...patch } } : row
      )
    );
  };
  const error = createMemo(() => {
    const value = rule();
    const id = value.id?.trim() ?? '';
    const subject = value.subject?.trim() ?? '';
    if (!IDENTIFIER.test(id))
      return 'Укажите идентификатор правила: до 128 латинских букв, цифр или знаков _ . : / -.';
    if (props.rules.some((r, i) => i !== props.index && r.id === id))
      return 'Правило с таким идентификатором уже есть.';
    if (
      value.level === 'base' &&
      !['subscribed', 'unsubscribed'].includes(subject)
    )
      return 'Выберите состояние подписки.';
    if (value.level === 'type' && !['person', 'agent'].includes(subject))
      return 'Выберите тип субъекта.';
    if (
      ['account', 'user', 'key'].includes(value.level ?? '')
        ? !UUID.test(subject)
        : !IDENTIFIER.test(subject)
    )
      return 'Укажите корректный субъект для выбранного уровня.';
    if (value.level === 'key' && !UUID.test(value.account_id?.trim() ?? ''))
      return 'Для ключа нужен UUID аккаунта.';
    if (!value.access && !limits().length)
      return 'Укажите уровень доступа или добавьте ограничение.';
    if (value.mandatory && value.access && value.access !== 'deny')
      return 'Обязательное правило может задавать только запрет или жёсткий лимит.';
    if (
      value.priority !== undefined &&
      (!Number.isInteger(value.priority) ||
        value.priority < -2_147_483_648 ||
        value.priority > 2_147_483_647)
    )
      return 'Приоритет — целое 32-битное число.';
    const unique = new Set<string>();
    for (const { limit } of limits()) {
      const scope = limit.scope ?? 'channel';
      const key = `${scope}:${limit.period}:${limit.metric}:${limit.id ?? ''}`;
      if (unique.has(key))
        return 'Область, период и метрика не должны повторяться для одного объекта.';
      unique.add(key);
      if (
        limit.value === '' ||
        (typeof limit.value === 'number' &&
          (!Number.isSafeInteger(limit.value) || limit.value < 0))
      )
        return 'Введите целый неотрицательный лимит.';
      if (
        value.mandatory &&
        (limit.value === 'inherit' || limit.value === 'unlimited')
      )
        return 'Для обязательного правила нужен жёсткий предел или запрет.';
      if (scope === 'account' && value.channel)
        return 'Ограничение аккаунта действует на оба канала.';
      if (
        ['profile', 'team', 'workspace'].includes(scope) &&
        value.channel !== 'internal'
      )
        return 'Для профиля, команды и пространства выберите внутренний канал.';
      if (limit.period === 'concurrent' && limit.metric !== 'requests')
        return 'Для параллельности применяется только метрика запросов.';
      if (limit.period === 'minute' && limit.metric === 'budgetMicroUsd')
        return 'Бюджет за минуту не поддерживается.';
    }
    return undefined;
  });
  const options = (items: readonly (readonly [string, string])[]) => (
    <For each={items}>
      {([value, title]) => <option value={value}>{title}</option>}
    </For>
  );
  return (
    <>
      <h3>Правило</h3>
      <div class="owner-form owner-form-grid">
        <label>
          Идентификатор правила
          <input
            value={rule().id ?? ''}
            onInput={(e) => patch({ id: e.currentTarget.value })}
          />
        </label>
        <label>
          Область правила
          <select
            value={rule().level}
            onChange={(e) =>
              patch({ level: e.currentTarget.value, subject: '' })
            }
          >
            {options(LEVELS)}
          </select>
        </label>
        <SwitchSubject
          rule={rule()}
          onChange={(subject) => patch({ subject })}
        />
        <Show when={rule().level === 'key'}>
          <label>
            UUID аккаунта ключа
            <input
              value={rule().account_id ?? ''}
              onInput={(e) => patch({ account_id: e.currentTarget.value })}
            />
          </label>
        </Show>
        <label>
          Канал
          <select
            value={rule().channel ?? ''}
            onChange={(e) => patch({ channel: e.currentTarget.value || null })}
          >
            {options([
              ['', 'Оба'],
              ['internal', 'Внутренний'],
              ['external', 'Внешний'],
            ])}
          </select>
        </label>
        <label>
          Уровень доступа
          <select
            value={rule().access ?? ''}
            onChange={(e) => patch({ access: e.currentTarget.value || null })}
          >
            {options(ACCESS)}
          </select>
        </label>
        <label>
          Приоритет правила
          <input
            type="number"
            value={rule().priority ?? 0}
            onInput={(e) => patch({ priority: e.currentTarget.valueAsNumber })}
          />
        </label>
        <label class="owner-inline-check">
          <input
            type="checkbox"
            checked={rule().mandatory ?? false}
            onChange={(e) => patch({ mandatory: e.currentTarget.checked })}
          />
          Обязательное правило
        </label>
      </div>
      <h3>Ограничения</h3>
      <For each={limits().map((row) => row.key)}>
        {(key, index) => {
          const value = () => limits().find((row) => row.key === key)!.limit;
          const set = (patch: Partial<RuleLimit>) =>
            updateLimit(index(), patch);
          const mode = () =>
            typeof value().value === 'number' || value().value === ''
              ? 'amount'
              : String(value().value);
          return (
            <fieldset class="owner-fieldset">
              <legend>Ограничение {index() + 1}</legend>
              <div class="owner-form owner-form-grid">
                <label>
                  Область
                  <select
                    value={value().scope ?? 'channel'}
                    disabled={!!value().id}
                    onChange={(e) => set({ scope: e.currentTarget.value })}
                  >
                    {options(SCOPES)}
                  </select>
                </label>
                <label>
                  Период
                  <select
                    value={value().period}
                    onChange={(e) => set({ period: e.currentTarget.value })}
                  >
                    {options(PERIODS)}
                  </select>
                </label>
                <label>
                  Метрика
                  <select
                    value={value().metric}
                    onChange={(e) => set({ metric: e.currentTarget.value })}
                  >
                    {options(METRICS)}
                  </select>
                </label>
                <label>
                  Режим лимита
                  <select
                    value={mode()}
                    onChange={(e) =>
                      set({
                        value:
                          e.currentTarget.value === 'amount'
                            ? ''
                            : e.currentTarget.value,
                      })
                    }
                  >
                    {options([
                      ['amount', 'Число'],
                      ['inherit', 'Наследовать'],
                      ['deny', 'Запретить'],
                      ['unlimited', 'Без ограничения'],
                    ])}
                  </select>
                </label>
                <Show when={mode() === 'amount'}>
                  <label>
                    Лимит
                    <input
                      type="number"
                      min="0"
                      max={Number.MAX_SAFE_INTEGER}
                      value={String(value().value)}
                      onInput={(e) =>
                        set({
                          value:
                            e.currentTarget.value === ''
                              ? ''
                              : e.currentTarget.valueAsNumber,
                        })
                      }
                    />
                  </label>
                </Show>
              </div>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  setLimits((current) => current.filter((r) => r.key !== key))
                }
              >
                Убрать ограничение {index() + 1}
              </Button>
            </fieldset>
          );
        }}
      </For>
      <div class="owner-row-actions">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={() =>
            setLimits((current) => [
              ...current,
              {
                key: {},
                limit: {
                  scope: 'channel',
                  period: 'day',
                  metric: 'requests',
                  value: '',
                },
              },
            ])
          }
        >
          Добавить ограничение
        </Button>
        <Button
          type="button"
          variant="primary"
          size="sm"
          disabled={!!error()}
          onClick={() =>
            props.onSave({
              ...rule(),
              id: rule().id!.trim(),
              subject: rule().subject!.trim(),
              account_id:
                rule().level === 'key' ? rule().account_id?.trim() : undefined,
              limits: limits().map((row) => row.limit),
            })
          }
        >
          Внести в черновик
        </Button>
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={props.onCancel}
        >
          Отменить правку
        </Button>
      </div>
      <Show when={error()}>
        <p role="status" class="owner-note">
          {error()}
        </p>
      </Show>
    </>
  );
}

function SwitchSubject(props: {
  rule: PolicyRule;
  onChange: (subject: string) => void;
}) {
  return (
    <label>
      Субъект
      <Show
        when={props.rule.level === 'base' || props.rule.level === 'type'}
        fallback={
          <input
            value={props.rule.subject ?? ''}
            onInput={(e) => props.onChange(e.currentTarget.value)}
          />
        }
      >
        <select
          value={props.rule.subject ?? ''}
          onChange={(e) => props.onChange(e.currentTarget.value)}
        >
          <option value="">Выберите…</option>
          {props.rule.level === 'base' ? (
            <>
              <option value="subscribed">С подпиской</option>
              <option value="unsubscribed">Без подписки</option>
            </>
          ) : (
            <>
              <option value="person">Человек</option>
              <option value="agent">Агент</option>
            </>
          )}
        </select>
      </Show>
    </label>
  );
}
