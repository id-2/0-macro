import { t } from '@app/lib/i18n';
import { arithmeticField } from '@app/lib/utils/arithmetic';
import Trash from '@icon/system/regular/trash.svg';
import { Button, Input } from '@ui';
import { createMemo, createSignal, For, Index, Show } from 'solid-js';
import { BlockScroll } from './BlockScroll';
import {
  type BlockRules,
  conditionsMatchFields,
  MAX_CONDITIONS,
  MAX_FORMULAS,
  OPERATORS,
  rulesSchema,
} from './block-rules';
import type { BlockViewConfig, BlockViewRow } from './block-views';

const LABELS = {
  contains: 'markdownEditor.rulesContains',
  equals: 'markdownEditor.rulesEquals',
  gt: 'markdownEditor.rulesGreater',
  lt: 'markdownEditor.rulesLess',
  empty: 'markdownEditor.rulesEmpty',
  present: 'markdownEditor.rulesPresent',
} as const;

export function BlockRuleEditor(props: {
  rows: readonly Pick<BlockViewRow, 'fields' | 'fieldTypes'>[];
  fields: string[];
  numbers: string[];
  dates: Set<string>;
  original: BlockViewConfig;
  onClose: () => void;
  onApply: (next: BlockViewConfig) => void;
}) {
  const initial = props.original;
  // A rename may temporarily give two formulas the same display name.
  // Keep local identities until Apply, including through removal and reordering.
  let sequence = 0;
  const [formulas, setFormulas] = createSignal(
    (initial.rules?.formulas ?? []).map((f) => ({
      ...f,
      id: 'draft:' + sequence++,
    }))
  );
  function draftColumn(column: string) {
    if (!column.startsWith('calc:')) return column;
    const matches = formulas().filter(
      (f) => 'calc:' + f.name.trim() === column
    );
    return matches.length === 1 ? matches[0].id : 'draft:missing';
  }
  function savedColumn(key: string) {
    if (!key.startsWith('draft:')) return key;
    const row = formulas().find((f) => f.id === key);
    return row ? 'calc:' + row.name.trim() : '';
  }
  const sort = draftColumn(initial.sort);
  const group = draftColumn(initial.group);
  const pivotColumns = draftColumn(initial.columns ?? '');
  const [conditions, setConditions] = createSignal(
    (initial.rules?.conditions ?? []).map((c) => ({
      ...c,
      column: draftColumn(c.column),
    }))
  );
  const [match, setMatch] = createSignal<BlockRules['match']>(
    initial.rules?.match ?? 'all'
  );
  const [active, setActive] = createSignal(0);
  const [error, setError] = createSignal(false);
  const formulaNames: HTMLInputElement[] = [];
  const conditionColumns: HTMLSelectElement[] = [];
  let addFormulaButton: HTMLButtonElement | undefined;
  let addConditionButton: HTMLButtonElement | undefined;
  function focusControl(control: () => HTMLElement | undefined) {
    queueMicrotask(() => {
      const element = control();
      if (element?.isConnected) element.focus();
    });
  }
  const columns = createMemo(() => [
    { key: 'text', label: t('markdownEditor.viewBlock') },
    { key: 'tag', label: t('markdownEditor.viewFirstTag') },
    ...props.fields.map((key) => ({ key: 'field:' + key, label: key })),
    ...formulas()
      .filter((f) => f.name.trim())
      .map((f) => ({
        key: f.id,
        label: 'ƒ ' + f.name.trim(),
      })),
  ]);
  function comparable(column: string) {
    if (column.startsWith('draft:')) return true;
    if (!column.startsWith('field:')) return false;
    const name = column.slice(6);
    return props.numbers.includes(name) || props.dates.has(name);
  }

  function patchFormula(
    index: number,
    values: Partial<BlockRules['formulas'][number]>
  ) {
    setError(false);
    setFormulas((list) =>
      list.map((item, i) => (i === index ? { ...item, ...values } : item))
    );
  }
  function patchCondition(
    index: number,
    values: Partial<BlockRules['conditions'][number]>
  ) {
    setError(false);
    setConditions((list) =>
      list.map((item, i) => (i === index ? { ...item, ...values } : item))
    );
  }
  function apply() {
    const rules = rulesSchema.safeParse({
      formulas: formulas().map(({ name, expression }) => ({
        name,
        expression,
      })),
      conditions: conditions().map((c) => ({
        ...c,
        column: savedColumn(c.column),
      })),
      match: match(),
    }).data;
    if (!rules || !conditionsMatchFields(rules, props.rows))
      return setError(true);
    const next = {
      ...initial,
      sort: savedColumn(sort),
      group: savedColumn(group),
      columns: savedColumn(pivotColumns) || undefined,
    };
    if (!next.sort) next.descending = false;
    if (rules.formulas.length || rules.conditions.length) next.rules = rules;
    else delete next.rules;
    props.onApply(next);
  }
  return (
    <BlockScroll>
      <div
        class="ph-no-capture mx-auto flex max-w-2xl flex-col gap-4 p-4 text-sm"
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === 'Escape' && !e.isComposing) props.onClose();
        }}
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="font-medium">{t('markdownEditor.rulesCalculations')}</h3>
          <Button
            ref={(element) => {
              addFormulaButton = element;
            }}
            size="sm"
            variant="secondary"
            disabled={formulas().length >= MAX_FORMULAS}
            onClick={() => {
              const index = formulas().length;
              setError(false);
              setActive(index);
              setFormulas((v) => [
                ...v,
                { id: 'draft:' + sequence++, name: '', expression: '' },
              ]);
              focusControl(() => formulaNames[index]);
            }}
          >
            {t('markdownEditor.rulesAddFormula')}
          </Button>
        </div>
        <p class="text-xs leading-relaxed text-ink-muted">
          {t('markdownEditor.rulesHelp')}
        </p>
        <Index each={formulas()}>
          {(formula, i) => (
            <div class="flex flex-wrap items-center gap-2">
              <div class="min-w-24 grow basis-28">
                <Input
                  ref={(element) => {
                    formulaNames[i] = element;
                  }}
                  size="sm"
                  maxlength={80}
                  aria-label={t('markdownEditor.rulesName')}
                  placeholder={t('markdownEditor.rulesName')}
                  value={formula().name}
                  onFocus={() => setActive(i)}
                  onInput={(e) =>
                    patchFormula(i, { name: e.currentTarget.value })
                  }
                />
              </div>
              <div class="min-w-24 grow-[2] basis-48">
                <Input
                  size="sm"
                  maxlength={256}
                  aria-label={t('markdownEditor.rulesExpression')}
                  placeholder={t('markdownEditor.rulesExample')}
                  value={formula().expression}
                  onFocus={() => setActive(i)}
                  onInput={(e) =>
                    patchFormula(i, { expression: e.currentTarget.value })
                  }
                />
              </div>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t('markdownEditor.rulesRemoveFormula')}
                onClick={() => {
                  setError(false);
                  setFormulas((list) => list.filter((_, n) => n !== i));
                  const next = Math.min(i, formulas().length - 1);
                  setActive(Math.max(0, next));
                  focusControl(() =>
                    next >= 0 ? formulaNames[next] : addFormulaButton
                  );
                }}
              >
                <Trash class="size-4" />
              </Button>
              <Show when={i === active() && props.numbers.length}>
                <div class="flex w-full flex-wrap items-center gap-1">
                  <For each={props.numbers}>
                    {(name) => (
                      <Button
                        variant="ghost"
                        size="xs"
                        onClick={() =>
                          patchFormula(i, {
                            expression:
                              formula().expression + arithmeticField(name),
                          })
                        }
                      >
                        <span class="max-w-32 truncate">{name}</span>
                      </Button>
                    )}
                  </For>
                </div>
              </Show>
            </div>
          )}
        </Index>
        <div class="flex flex-wrap items-center justify-between gap-2 border-t border-edge-muted pt-3">
          <h3 class="font-medium">{t('markdownEditor.rulesConditions')}</h3>
          <Button
            ref={(element) => {
              addConditionButton = element;
            }}
            size="sm"
            variant="secondary"
            disabled={conditions().length >= MAX_CONDITIONS}
            onClick={() => {
              const index = conditions().length;
              setError(false);
              setConditions((v) => [
                ...v,
                { column: 'text', op: 'contains', value: '' },
              ]);
              focusControl(() => conditionColumns[index]);
            }}
          >
            {t('markdownEditor.rulesAddCondition')}
          </Button>
        </div>
        <Show when={conditions().length > 1}>
          <select
            class="min-w-0 max-w-full rounded-md border border-edge-muted bg-surface px-2 py-1 text-sm"
            aria-label={t('markdownEditor.rulesMatch')}
            value={match()}
            onChange={(e) => {
              setError(false);
              setMatch(e.currentTarget.value === 'all' ? 'all' : 'any');
            }}
          >
            <option value="all">{t('markdownEditor.rulesAll')}</option>
            <option value="any">{t('markdownEditor.rulesAny')}</option>
          </select>
        </Show>
        <Index each={conditions()}>
          {(condition, i) => (
            <div class="flex flex-wrap items-center gap-2">
              <select
                ref={(element) => {
                  conditionColumns[i] = element;
                }}
                class="min-w-0 max-w-full rounded-md border border-edge-muted bg-surface px-2 py-1 text-sm grow basis-28"
                aria-label={t('markdownEditor.rulesColumn')}
                onChange={(e) => {
                  const column = e.currentTarget.value;
                  const op = condition().op;
                  patchCondition(i, {
                    column,
                    op:
                      !comparable(column) && (op === 'gt' || op === 'lt')
                        ? 'equals'
                        : op,
                  });
                }}
              >
                <Show
                  when={!columns().some((c) => c.key === condition().column)}
                >
                  <option selected value={condition().column}>
                    {condition().column.startsWith('draft:')
                      ? t('markdownEditor.rulesColumn')
                      : condition().column}
                  </option>
                </Show>
                <For each={columns()}>
                  {(column) => (
                    <option
                      selected={column.key === condition().column}
                      value={column.key}
                    >
                      {column.label}
                    </option>
                  )}
                </For>
              </select>
              <select
                class="min-w-0 max-w-full rounded-md border border-edge-muted bg-surface px-2 py-1 text-sm grow basis-24"
                aria-label={t('markdownEditor.rulesOperator')}
                onChange={(e) => {
                  const value = e.currentTarget.value;
                  const op = OPERATORS.find((o) => o === value);
                  if (op) patchCondition(i, { op });
                }}
              >
                <For
                  each={OPERATORS.filter(
                    (op) =>
                      (op !== 'gt' && op !== 'lt') ||
                      comparable(condition().column) ||
                      condition().op === op
                  )}
                >
                  {(op) => (
                    <option value={op} selected={op === condition().op}>
                      {t(LABELS[op])}
                    </option>
                  )}
                </For>
              </select>
              <Show
                when={
                  condition().op !== 'empty' && condition().op !== 'present'
                }
              >
                <div class="min-w-20 grow basis-24">
                  <Input
                    maxlength={256}
                    size="sm"
                    aria-label={t('markdownEditor.wsValue')}
                    placeholder={t('markdownEditor.wsValue')}
                    value={condition().value}
                    onInput={(e) =>
                      patchCondition(i, { value: e.currentTarget.value })
                    }
                  />
                </div>
              </Show>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={t('markdownEditor.rulesRemoveCondition')}
                onClick={() => {
                  setError(false);
                  setConditions((list) => list.filter((_, n) => n !== i));
                  const next = Math.min(i, conditions().length - 1);
                  focusControl(() =>
                    next >= 0 ? conditionColumns[next] : addConditionButton
                  );
                }}
              >
                <Trash class="size-4" />
              </Button>
            </div>
          )}
        </Index>
        <p class="text-xs text-ink-muted">
          {t('markdownEditor.rulesFilterHelp')}
        </p>
        <Show when={error()}>
          <p role="alert" class="text-xs text-failure-ink">
            {t('markdownEditor.rulesInvalid')}
          </p>
        </Show>
        <div class="flex flex-wrap justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={props.onClose}>
            {t('common.cancel')}
          </Button>
          <Button size="sm" onClick={apply}>
            {t('markdownEditor.rulesApply')}
          </Button>
        </div>
      </div>
    </BlockScroll>
  );
}
