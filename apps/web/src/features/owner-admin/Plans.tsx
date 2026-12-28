import { createMemo, createSignal, For, Index, type JSX, Show } from 'solid-js';
import { createStore } from 'solid-js/store';
import { AllocationPresets, type MatrixPool } from './AllocationsMatrix';
import type { AllocationsMatrixResponse, OwnerReason } from './client';
import { ReasonSelect } from './controls';
import { planName, saleName } from './labels';
import {
  type CommandDraft,
  CommandRunner,
  OwnerErrorView,
  OwnerLoading,
  OwnerUnknown,
  useOwnerAdmin,
  useOwnerQuery,
} from './OwnerAdmin';
import {
  type OwnerPlan,
  type PlanTermsPage,
  parsePlanTerms,
  planConsequences,
  planDraft,
  planForm,
  TERABYTE,
} from './plan-terms';
import {
  formatCount,
  formatStorage,
  formatUsd,
  OwnerNumber,
  OwnerTime,
} from './present';

const SALE_BADGES: Readonly<Record<string, string | undefined>> = {
  open: 'owner-badge-ok',
  price_not_charged_yet: 'owner-badge-warn',
  closed: 'owner-badge-quiet',
  free: 'owner-badge-quiet',
};

const price = (cents: number) => formatUsd(cents / 100);

/** A plan's value now, and whether it is built in or the owner's own. */
function PlanValue(props: {
  label: string;
  builtIn: number;
  own: number | null | undefined;
  format: (value: number) => string;
}) {
  return (
    <div>
      <dt>{props.label}</dt>
      <dd>
        {props.format(props.own ?? props.builtIn)}{' '}
        <span class="owner-note">
          {typeof props.own === 'number'
            ? `задано вами, встроенное: ${props.format(props.builtIn)}`
            : 'встроенное значение'}
        </span>
      </dd>
    </div>
  );
}

function PlanPrices(props: { plan: OwnerPlan }) {
  const charged = () => props.plan.built_in;
  const wanted = () => props.plan.terms;
  const row = (
    label: string,
    now: number | null | undefined,
    next: number | null | undefined
  ): JSX.Element => (
    <Show when={typeof now === 'number' || typeof next === 'number'}>
      <div>
        <dt>{label}</dt>
        <dd>
          {typeof now === 'number' ? price(now) : 'не продаётся'}{' '}
          <span class="owner-note">за место в месяц</span>
          <Show when={typeof next === 'number' && next !== now && next}>
            {(value) => (
              <div class="owner-note">
                Вы хотите {price(value())}. Эта цена ещё не заведена в платёжной
                системе.
              </div>
            )}
          </Show>
        </dd>
      </div>
    </Show>
  );
  return (
    <>
      {row(
        'Цена помесячно',
        charged().monthly_price_cents,
        wanted().monthly_price_cents
      )}
      {row(
        'Цена при оплате за год',
        charged().annual_price_per_month_cents,
        wanted().annual_price_per_month_cents
      )}
    </>
  );
}

function PlanCard(props: {
  plan: OwnerPlan;
  storageMaxBytes: number;
  reason: OwnerReason;
  onApplied: () => void;
}) {
  const [editing, setEditing] = createSignal(false);
  const name = () => planName(props.plan.tier);
  const isFree = () => props.plan.tier === 'free';
  let editButton!: HTMLButtonElement;
  const close = () => {
    setEditing(false);
    editButton.focus();
  };
  return (
    <article class="owner-card owner-stack" aria-label={`Тариф ${name()}`}>
      <div class="owner-card-head">
        <h3>{name()}</h3>
        <span
          class={`owner-badge ${SALE_BADGES[props.plan.sale] ?? 'owner-badge-quiet'}`}
        >
          {saleName(props.plan.sale)}
        </span>
      </div>
      <Show when={props.plan.terms.description}>
        {(text) => <p>{text()}</p>}
      </Show>
      <dl class="owner-kv">
        <Show when={!isFree()}>
          <PlanPrices plan={props.plan} />
        </Show>
        <PlanValue
          label="Активные автоматизации"
          builtIn={props.plan.built_in.max_active_routines}
          own={props.plan.terms.max_active_routines}
          format={(value) => `до ${formatCount(value)}`}
        />
        <PlanValue
          label="Хранилище на человека"
          builtIn={props.plan.built_in.storage_quota_bytes}
          own={props.plan.terms.storage_quota_bytes}
          format={formatStorage}
        />
        <div>
          <dt>Включённый расход ИИ</dt>
          <dd>
            <OwnerNumber
              value={props.plan.built_in.included_ai_cents}
              format={price}
              note="Сервер не передал это значение"
            />{' '}
            <span class="owner-note">
              в месяц по цене поставщика, задаётся в настройках сервера
            </span>
          </dd>
        </div>
        <div>
          <dt>Людей на тарифе</dt>
          <dd>
            <Show
              when={props.plan.people}
              fallback={
                <OwnerUnknown
                  label="не подсчитано"
                  note="Подсчёт не уложился в отведённое время"
                />
              }
            >
              {(people) => formatCount(people().total)}
            </Show>
            <Show when={props.plan.people?.assigned}>
              {(assigned) => (
                <span class="owner-note">
                  , из них назначено вами: {formatCount(assigned())}
                </span>
              )}
            </Show>
          </dd>
        </div>
        <div>
          <dt>Преимущества</dt>
          <dd>
            <Show
              when={props.plan.terms.benefits?.length}
              fallback={<span class="owner-note">Встроенный список сайта</span>}
            >
              <ul class="owner-plain-list">
                <For each={props.plan.terms.benefits}>
                  {(line) => <li>{line}</li>}
                </For>
              </ul>
            </Show>
          </dd>
        </div>
        <div>
          <dt>Изменён</dt>
          <dd>
            <OwnerTime
              value={props.plan.changed_at}
              empty={<span class="owner-note">Ещё не меняли</span>}
            />
          </dd>
        </div>
      </dl>
      <div class="owner-row-actions owner-actions-inline">
        <button
          type="button"
          class="owner-btn"
          ref={editButton}
          aria-expanded={editing()}
          onClick={() => setEditing((open) => !open)}
        >
          {editing() ? 'Закрыть' : `Изменить ${name()}`}
        </button>
      </div>
      {/* Keyed by revision: a saved plan starts a fresh form. */}
      <Show when={editing() && props.plan.terms.revision} keyed>
        <PlanEditor
          plan={props.plan}
          storageMaxBytes={props.storageMaxBytes}
          reason={props.reason}
          onApplied={() => {
            close();
            props.onApplied();
          }}
        />
      </Show>
    </article>
  );
}

function PlanEditor(props: {
  plan: OwnerPlan;
  storageMaxBytes: number;
  reason: OwnerReason;
  onApplied: () => void;
}) {
  const [form, setForm] = createStore(planForm(props.plan));
  const builtIn = () => props.plan.built_in;
  const draft = createMemo((): CommandDraft => {
    const result = planDraft(props.plan, form, props.storageMaxBytes);
    return {
      label: 'Проверить изменения',
      supported: result.ok,
      unsupportedReason: result.ok ? undefined : result.error,
      command: {
        command_id: '',
        reason: props.reason,
        action: {
          kind: 'change',
          domain: 'plans',
          input: result.ok ? result.input : {},
        },
      },
    };
  });
  const annual = () => builtIn().annual_price_per_month_cents;
  return (
    <div>
      <p class="owner-note">
        Пустое поле оставляет встроенное значение, оно показано подсказкой.
      </p>
      <div class="owner-form owner-form-grid">
        <Show when={props.plan.tier !== 'free'}>
          <label>
            Цена помесячно, $ за место
            <input
              inputmode="decimal"
              value={form.monthlyPrice}
              placeholder={String(builtIn().monthly_price_cents / 100)}
              onInput={(event) =>
                setForm('monthlyPrice', event.currentTarget.value)
              }
            />
          </label>
          <label>
            Цена при оплате за год, $ в месяц
            <input
              inputmode="decimal"
              value={form.annualPrice}
              placeholder={
                typeof annual() === 'number'
                  ? String((annual() ?? 0) / 100)
                  : 'не продаётся'
              }
              onInput={(event) =>
                setForm('annualPrice', event.currentTarget.value)
              }
            />
          </label>
        </Show>
        <label>
          Активных автоматизаций, не больше
          <input
            inputmode="numeric"
            value={form.routines}
            placeholder={String(builtIn().max_active_routines)}
            onInput={(event) => setForm('routines', event.currentTarget.value)}
          />
        </label>
        <label>
          Хранилище на человека, ТБ
          <input
            inputmode="decimal"
            value={form.storageTb}
            placeholder={String(builtIn().storage_quota_bytes / TERABYTE)}
            onInput={(event) => setForm('storageTb', event.currentTarget.value)}
          />
        </label>
      </div>
      <div class="owner-form">
        <label>
          Описание, его видят при выборе тарифа
          <textarea
            rows={2}
            value={form.description}
            onInput={(event) =>
              setForm('description', event.currentTarget.value)
            }
          />
        </label>
        <label>
          Преимущества, по одному в строке
          <textarea
            rows={5}
            value={form.benefits}
            placeholder="Пусто: сайт показывает встроенный список"
            onInput={(event) => setForm('benefits', event.currentTarget.value)}
          />
        </label>
        <Show when={props.plan.tier !== 'free'}>
          <label class="owner-inline-check">
            <input
              type="checkbox"
              checked={form.saleClosed}
              onChange={(event) =>
                setForm('saleClosed', event.currentTarget.checked)
              }
            />
            Закрыть продажу тарифа
          </label>
        </Show>
      </div>
      <Show when={planConsequences(props.plan, form).length > 0}>
        <div class="owner-status" role="status">
          <strong>Что произойдёт</strong>
          <ul class="owner-plain-list">
            <For each={planConsequences(props.plan, form)}>
              {(note) => <li>{note}</li>}
            </For>
          </ul>
        </div>
      </Show>
      <CommandRunner draft={draft} onApplied={props.onApplied} />
    </div>
  );
}

/** The model limits a plan gives in each pool, next to the plan's terms. */
function PlanModelLimits(props: { reason: OwnerReason }) {
  const owner = useOwnerAdmin();
  const pools = useOwnerQuery<MatrixPool[]>(
    () => 'plans:pools',
    async (ctx) => {
      const page = (await owner
        .client()
        .readDomain(ctx, owner.csrf() ?? '', 'allocations', {
          limit: 1,
        })) as AllocationsMatrixResponse;
      return page.pools;
    }
  );
  return (
    <Show
      when={!pools.loading()}
      fallback={<OwnerLoading label="Загружаю пулы…" />}
    >
      <Show when={pools.error()}>
        {(error) => <OwnerErrorView error={error()} onRetry={pools.refetch} />}
      </Show>
      <Show when={pools.data()}>
        {(list) => <AllocationPresets pools={list()} reason={props.reason} />}
      </Show>
    </Show>
  );
}

/**
 * The plan constructor: what each plan costs and gives, whether it is sold,
 * and the model limits behind it.
 */
export function Plans() {
  const owner = useOwnerAdmin();
  const [reason, setReason] = createSignal<OwnerReason>('entitlement_change');
  const result = useOwnerQuery<PlanTermsPage>(
    () => 'plans',
    async (ctx) =>
      parsePlanTerms(
        await owner.client().readDomain(ctx, owner.csrf() ?? '', 'plans', {})
      )
  );
  return (
    <section class="owner-section owner-stack" aria-label="Тарифы">
      <h2>Тарифы</h2>
      <p class="owner-note">
        Условия действуют для всех, кто на тарифе. Свой тариф человек выбирает
        сам в настройках оплаты. Назначить тариф одному человеку на срок можно в
        его карточке: такое назначение даёт хранилище и лимиты моделей, но не
        меняет оплату и включённый расход ИИ.
      </p>
      <div class="owner-row-actions owner-actions-inline">
        <button
          type="button"
          class="owner-btn"
          onClick={() => owner.setSection('people')}
        >
          Назначить человеку
        </button>
        <button
          type="button"
          class="owner-btn"
          onClick={() => owner.setSection('allocations')}
        >
          Личные лимиты моделей
        </button>
      </div>
      <div class="owner-form owner-form-grid">
        <ReasonSelect value={reason()} onChange={setReason} />
      </div>
      <Show when={result.loading()}>
        <OwnerLoading label="Загружаю тарифы…" />
      </Show>
      <Show when={result.error()}>
        {(error) => <OwnerErrorView error={error()} onRetry={result.refetch} />}
      </Show>
      <Show when={result.data()}>
        {(page) => (
          <>
            <p class="owner-note">
              Данные на <OwnerTime value={page().generated_at} />
            </p>
            <div class="owner-columns">
              {/* Positions are fixed, so a refetch keeps an open form. */}
              <Index each={page().plans}>
                {(plan) => (
                  <PlanCard
                    plan={plan()}
                    storageMaxBytes={page().storage_max_bytes}
                    reason={reason()}
                    onApplied={result.refetch}
                  />
                )}
              </Index>
            </div>
          </>
        )}
      </Show>
      <PlanModelLimits reason={reason()} />
    </section>
  );
}
