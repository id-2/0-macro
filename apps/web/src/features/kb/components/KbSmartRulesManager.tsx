import { t } from '@app/lib/i18n';
import TrashIcon from '@icon/system/regular/trash.svg';
import { Badge, Button, Input } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  buildSmartRuleActions,
  flattenDatabaseGroups,
  type KbGroupLike,
  type KbSmartRuleActionPayload,
} from '../core/kb-organization';

export type KbSmartRuleTriggerValue =
  | 'on_import'
  | 'on_tag'
  | 'scheduled'
  | 'manual';

/** Run intervals offered for scheduled rules, in minutes. */
export const KB_SMART_RULE_INTERVALS = [60, 1440, 10080] as const;

function intervalLabel(minutes: number): string {
  switch (minutes) {
    case 60:
      return t('kb.dialogSmartRuleIntervalHourly');
    case 1440:
      return t('kb.dialogSmartRuleIntervalDaily');
    case 10080:
      return t('kb.dialogSmartRuleIntervalWeekly');
    default:
      return t('kb.dialogSmartRuleIntervalMinutes', { minutes });
  }
}

export interface KbSmartRuleViewItem {
  id: string;
  databaseId: string;
  name: string;
  enabled: boolean;
  triggerKind: KbSmartRuleTriggerValue;
  scheduleIntervalMinutes?: number | null;
  filterQuery: string;
  actions: readonly KbSmartRuleActionPayload[];
}

/** A routine the caller owns, offered as a Smart Rule `run_routine` target. */
export interface KbRoutineOption {
  id: string;
  name: string;
}

export interface KbSmartRulesManagerProps {
  databaseId: string;
  databaseName?: string;
  rules: readonly KbSmartRuleViewItem[];
  groups: readonly KbGroupLike[];
  routines: readonly KbRoutineOption[];
  isLoading?: boolean;
  isMutating?: boolean;
  onCreateRule: (draft: {
    databaseId: string;
    name: string;
    enabled: boolean;
    triggerKind: KbSmartRuleTriggerValue;
    scheduleIntervalMinutes?: number;
    filterQuery: string;
    actions: KbSmartRuleActionPayload[];
  }) => Promise<void> | void;
  onToggleRule: (ruleId: string, enabled: boolean) => Promise<void> | void;
  onRunRule: (ruleId: string) => Promise<void> | void;
  onDeleteRule: (ruleId: string) => Promise<void> | void;
  onClose?: () => void;
}

function triggerLabel(trigger: KbSmartRuleTriggerValue): string {
  switch (trigger) {
    case 'on_import':
      return t('kb.dialogSmartRuleTriggerOnImport');
    case 'on_tag':
      return t('kb.dialogSmartRuleTriggerOnTag');
    case 'scheduled':
      return t('kb.dialogSmartRuleTriggerScheduled');
    case 'manual':
      return t('kb.dialogSmartRuleTriggerManual');
  }
}

export function KbSmartRulesManager(props: KbSmartRulesManagerProps) {
  const [name, setName] = createSignal('');
  const [triggerKind, setTriggerKind] =
    createSignal<KbSmartRuleTriggerValue>('on_import');
  const [intervalMinutes, setIntervalMinutes] = createSignal<number>(
    KB_SMART_RULE_INTERVALS[1]
  );
  const [filterQuery, setFilterQuery] = createSignal('');
  const [addTagsRaw, setAddTagsRaw] = createSignal('');
  const [groupActionKind, setGroupActionKind] = createSignal<
    'none' | 'replicate_to_group' | 'move_to_group'
  >('none');
  const [targetGroupId, setTargetGroupId] = createSignal('');
  const [routineId, setRoutineId] = createSignal('');
  const [validationError, setValidationError] = createSignal('');

  const groupOptions = createMemo(() =>
    flattenDatabaseGroups(props.groups, props.databaseId)
  );

  const groupNameById = createMemo(() => {
    const map = new Map<string, string>();
    for (const g of groupOptions()) {
      map.set(g.projectId, g.pathLabel);
    }
    return map;
  });

  const routineNameById = createMemo(
    () => new Map(props.routines.map((r) => [r.id, r.name]))
  );

  createEffect(() => {
    const opts = groupOptions();
    if (!opts.some((o) => o.projectId === targetGroupId())) {
      setTargetGroupId(opts[0]?.projectId ?? '');
    }
  });

  createEffect(() => {
    if (routineId() && !routineNameById().has(routineId())) {
      setRoutineId('');
    }
  });

  const formatActionSummary = (action: KbSmartRuleActionPayload): string => {
    switch (action.kind) {
      case 'add_tags':
        return `+${action.tags.join(', +')}`;
      case 'replicate_to_group':
        return `${t('kb.actionReplicateToGroup')}: ${groupNameById().get(action.groupId) ?? action.groupId}`;
      case 'move_to_group':
        return `${t('kb.actionFileToGroup')}: ${groupNameById().get(action.groupId) ?? action.groupId}`;
      case 'run_routine':
        return `${t('kb.actionRunRoutine')}: ${routineNameById().get(action.routineId) ?? action.routineId}`;
    }
  };

  const handleSubmit = async (e: SubmitEvent) => {
    e.preventDefault();
    const trimmedName = name().trim();
    if (!trimmedName || props.isMutating) return;
    const actions = buildSmartRuleActions({
      addTagsRaw: addTagsRaw(),
      groupActionKind: groupActionKind(),
      targetGroupId: targetGroupId(),
      routineId: routineId(),
    });
    if (actions.length === 0) {
      setValidationError(t('kb.dialogSmartRuleActionRequired'));
      return;
    }
    setValidationError('');
    await props.onCreateRule({
      databaseId: props.databaseId,
      name: trimmedName,
      enabled: true,
      triggerKind: triggerKind(),
      scheduleIntervalMinutes:
        triggerKind() === 'scheduled' ? intervalMinutes() : undefined,
      filterQuery: filterQuery().trim(),
      actions,
    });
    setName('');
    setFilterQuery('');
    setAddTagsRaw('');
    setGroupActionKind('none');
    setRoutineId('');
  };

  return (
    <div
      class="flex max-h-[80vh] flex-col gap-4 overflow-y-auto"
      data-testid="kb-smart-rules-manager"
    >
      <div>
        <h2 class="text-sm font-semibold text-ink">
          {t('kb.dialogSmartRulesTitle')}
          <Show when={props.databaseName}>
            {(dbName) => (
              <span class="ml-1.5 font-normal text-ink-muted">
                ({dbName()})
              </span>
            )}
          </Show>
        </h2>
        <p class="mt-0.5 text-xs text-ink-muted">
          {t('kb.dialogSmartRulesSubtitle')}
        </p>
      </div>

      {/* Existing rules list */}
      <div class="flex flex-col gap-2">
        <Show when={props.isLoading}>
          <Skeleton.Root label={t('common.loading')}>
            <Skeleton.Box class="h-14 w-full" />
          </Skeleton.Root>
        </Show>

        <Show when={!props.isLoading && props.rules.length === 0}>
          <p
            class="rounded-md border border-edge-subtle bg-surface-subtle px-3 py-2 text-xs text-ink-muted"
            data-testid="kb-smart-rules-empty"
          >
            {t('kb.dialogSmartRulesEmpty')}
          </p>
        </Show>

        <For each={props.rules}>
          {(rule) => (
            <div
              data-testid={`kb-smart-rule-row-${rule.id}`}
              class="flex flex-col gap-1.5 rounded-md border border-edge-subtle bg-surface-subtle p-2.5 text-xs"
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-1.5">
                  <span class="truncate font-medium text-ink">{rule.name}</span>
                  <Badge size="sm" variant="secondary">
                    {triggerLabel(rule.triggerKind)}
                  </Badge>
                  <Show when={rule.scheduleIntervalMinutes}>
                    {(minutes) => (
                      <Badge size="sm" variant="secondary">
                        {intervalLabel(minutes())}
                      </Badge>
                    )}
                  </Show>
                  <Badge
                    size="sm"
                    variant={rule.enabled ? 'accent' : 'secondary'}
                  >
                    {rule.enabled
                      ? t('kb.dialogSmartRuleEnabled')
                      : t('kb.dialogSmartRuleDisabled')}
                  </Badge>
                </div>

                <div class="flex items-center gap-1">
                  <Button
                    type="button"
                    size="xs"
                    variant="secondary"
                    disabled={props.isMutating}
                    data-testid={`kb-run-smart-rule-${rule.id}`}
                    onClick={() => {
                      void props.onRunRule(rule.id);
                    }}
                  >
                    {t('kb.actionRunSmartRule')}
                  </Button>
                  <Button
                    type="button"
                    size="xs"
                    variant="ghost"
                    disabled={props.isMutating}
                    data-testid={`kb-toggle-smart-rule-${rule.id}`}
                    onClick={() => {
                      void props.onToggleRule(rule.id, !rule.enabled);
                    }}
                  >
                    {rule.enabled
                      ? t('kb.dialogSmartRuleDisabled')
                      : t('kb.dialogSmartRuleEnabled')}
                  </Button>
                  <Button
                    type="button"
                    size="icon-xs"
                    variant="ghost"
                    aria-label={t('kb.actionDelete')}
                    disabled={props.isMutating}
                    data-testid={`kb-delete-smart-rule-${rule.id}`}
                    onClick={() => {
                      void props.onDeleteRule(rule.id);
                    }}
                  >
                    <TrashIcon class="size-3.5" />
                  </Button>
                </div>
              </div>

              <Show when={rule.filterQuery.trim().length > 0}>
                <code class="truncate font-mono text-[11px] text-ink-muted">
                  {rule.filterQuery}
                </code>
              </Show>

              <div class="flex flex-wrap gap-1">
                <For each={rule.actions}>
                  {(act) => (
                    <Badge size="sm" variant="secondary">
                      {formatActionSummary(act)}
                    </Badge>
                  )}
                </For>
              </div>
            </div>
          )}
        </For>
      </div>

      {/* Create Smart Rule form */}
      <form
        class="flex flex-col gap-2.5 border-t border-edge-subtle pt-3"
        onSubmit={(e) => {
          void handleSubmit(e);
        }}
      >
        <h3 class="text-xs font-semibold text-ink">
          {t('kb.actionNewSmartRule')}
        </h3>

        <label class="text-xs text-ink-muted">
          {t('kb.dialogSmartRuleNameLabel')}
          <Input
            class="mt-1"
            value={name()}
            placeholder={t('kb.dialogSmartRuleNamePlaceholder')}
            data-testid="kb-smart-rule-name-input"
            onInput={(e) => setName(e.currentTarget.value)}
          />
        </label>

        <div class="flex flex-col gap-1">
          <span class="text-xs text-ink-muted">
            {t('kb.dialogSmartRuleTriggerLabel')}
          </span>
          <div class="flex flex-wrap gap-1.5">
            <For
              each={
                [
                  ['on_import', t('kb.dialogSmartRuleTriggerOnImport')],
                  ['on_tag', t('kb.dialogSmartRuleTriggerOnTag')],
                  ['scheduled', t('kb.dialogSmartRuleTriggerScheduled')],
                  ['manual', t('kb.dialogSmartRuleTriggerManual')],
                ] as const
              }
            >
              {([val, label]) => (
                <Button
                  type="button"
                  size="xs"
                  variant={triggerKind() === val ? 'primary' : 'secondary'}
                  data-testid={`kb-smart-rule-trigger-${val}`}
                  onClick={() => setTriggerKind(val)}
                >
                  {label}
                </Button>
              )}
            </For>
          </div>
        </div>

        <Show when={triggerKind() === 'scheduled'}>
          <div class="flex flex-col gap-1">
            <span class="text-xs text-ink-muted">
              {t('kb.dialogSmartRuleIntervalLabel')}
            </span>
            <div class="flex flex-wrap gap-1.5">
              <For each={KB_SMART_RULE_INTERVALS}>
                {(minutes) => (
                  <Button
                    type="button"
                    size="xs"
                    variant={
                      intervalMinutes() === minutes ? 'primary' : 'secondary'
                    }
                    data-testid={`kb-smart-rule-interval-${minutes}`}
                    onClick={() => setIntervalMinutes(minutes)}
                  >
                    {intervalLabel(minutes)}
                  </Button>
                )}
              </For>
            </div>
          </div>
        </Show>

        <label class="text-xs text-ink-muted">
          {t('kb.dialogSmartRuleFilterLabel')}
          <Input
            class="mt-1"
            value={filterQuery()}
            placeholder={t('kb.dialogSmartRuleFilterPlaceholder')}
            data-testid="kb-smart-rule-filter-input"
            onInput={(e) => setFilterQuery(e.currentTarget.value)}
          />
        </label>

        <label class="text-xs text-ink-muted">
          {t('kb.dialogSmartRuleAddTagsLabel')}
          <Input
            class="mt-1"
            value={addTagsRaw()}
            placeholder={t('kb.dialogSmartRuleAddTagsPlaceholder')}
            data-testid="kb-smart-rule-tags-input"
            onInput={(e) => setAddTagsRaw(e.currentTarget.value)}
          />
        </label>

        <Show when={groupOptions().length > 0}>
          <div class="flex flex-col gap-1.5">
            <span class="text-xs text-ink-muted">
              {t('kb.dialogSmartRuleGroupActionLabel')}
            </span>
            <div class="flex flex-wrap gap-1.5">
              <For
                each={
                  [
                    ['none', t('kb.dialogSmartRuleGroupActionNone')],
                    [
                      'replicate_to_group',
                      t('kb.dialogSmartRuleGroupActionReplicate'),
                    ],
                    ['move_to_group', t('kb.dialogSmartRuleGroupActionMove')],
                  ] as const
                }
              >
                {([mode, label]) => (
                  <Button
                    type="button"
                    size="xs"
                    variant={
                      groupActionKind() === mode ? 'primary' : 'secondary'
                    }
                    data-testid={`kb-smart-rule-group-action-${mode}`}
                    onClick={() => setGroupActionKind(mode)}
                  >
                    {label}
                  </Button>
                )}
              </For>
            </div>

            <Show when={groupActionKind() !== 'none'}>
              <label class="text-xs text-ink-muted">
                {t('kb.dialogSmartRuleTargetGroupLabel')}
                <select
                  value={targetGroupId()}
                  data-testid="kb-smart-rule-target-group-select"
                  onChange={(e) => setTargetGroupId(e.currentTarget.value)}
                  class="mt-1 w-full rounded-md border border-edge bg-surface px-2 py-1.5 text-xs text-ink"
                >
                  <For each={groupOptions()}>
                    {(opt) => (
                      <option value={opt.projectId}>{opt.pathLabel}</option>
                    )}
                  </For>
                </select>
              </label>
            </Show>
          </div>
        </Show>

        <Show when={props.routines.length > 0}>
          <label class="text-xs text-ink-muted">
            {t('kb.dialogSmartRuleRoutineLabel')}
            <select
              value={routineId()}
              data-testid="kb-smart-rule-routine-select"
              onChange={(e) => setRoutineId(e.currentTarget.value)}
              class="mt-1 w-full rounded-md border border-edge bg-surface px-2 py-1.5 text-xs text-ink"
            >
              <option value="">{t('kb.dialogSmartRuleRoutineNone')}</option>
              <For each={props.routines}>
                {(routine) => (
                  <option value={routine.id}>{routine.name}</option>
                )}
              </For>
            </select>
            <span class="mt-1 block text-[11px] text-ink-muted">
              {t('kb.dialogSmartRuleRoutineHint')}
            </span>
          </label>
        </Show>

        <Show when={validationError()}>
          {(err) => (
            <p
              class="text-xs text-danger"
              data-testid="kb-smart-rule-validation-error"
            >
              {err()}
            </p>
          )}
        </Show>

        <div class="flex justify-end gap-2 pt-2">
          <Show when={props.onClose}>
            {(closeFn) => (
              <Button type="button" variant="ghost" onClick={() => closeFn()()}>
                {t('kb.actionCancel')}
              </Button>
            )}
          </Show>
          <Button
            type="submit"
            disabled={props.isMutating || name().trim().length === 0}
            data-testid="kb-smart-rule-create-submit"
          >
            {t('kb.actionCreate')}
          </Button>
        </div>
      </form>
    </div>
  );
}
