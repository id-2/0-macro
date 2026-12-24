// SolidJS UI contributions for `rox.agent.action-review`.

import type {
  ChatCardProps,
  ComponentProps,
  SlotProps,
} from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  DiffView,
  EmptyStatePanel,
  Input,
  Select,
  Tabs,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, onCleanup, Show } from 'solid-js';
import {
  type AdvisorRule,
  type AdvisorRuleAction,
  evaluateAdvisorRules,
  isValidAdvisorRule,
  loadAdvisorRules,
  loadReviewForRequest,
  loadReviews,
  MAX_ADVISOR_TIMEOUT_MS,
  parseSummaryDiff,
  type ReviewStatusResult,
  type RiskLevelView,
  saveAdvisorRules,
  type VerdictView,
} from './model';
import { subscribeRefresh } from './refresh';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

function riskBadgeVariant(
  risk: RiskLevelView | null
): 'success' | 'outline' | 'secondary' {
  if (risk === 'low') return 'success';
  if (risk === 'medium' || risk === 'high') return 'outline';
  return 'secondary';
}

function riskBadgeClass(risk: RiskLevelView | null): string | undefined {
  if (risk === 'medium') return 'border-warning/40 bg-warning-bg text-warning';
  if (risk === 'high') return 'border-failure/40 bg-failure-bg text-failure';
  return undefined;
}

function verdictBadgeVariant(
  verdict: VerdictView
): 'success' | 'outline' | 'secondary' {
  if (verdict === 'run') return 'success';
  if (verdict === 'prompt' || verdict === 'refuse') return 'outline';
  return 'secondary';
}

function verdictBadgeClass(verdict: VerdictView): string | undefined {
  if (verdict === 'prompt')
    return 'border-warning/40 bg-warning-bg text-warning';
  if (verdict === 'refuse')
    return 'border-failure/40 bg-failure-bg text-failure';
  return undefined;
}

function riskLabelKey(risk: RiskLevelView | null): string {
  if (risk === 'low') return 'ui_risk_low';
  if (risk === 'medium') return 'ui_risk_medium';
  if (risk === 'high') return 'ui_risk_high';
  return 'ui_risk_unknown';
}

function AdvisorRulesEditor(props: ComponentProps) {
  const [rules, setRules] = createSignal<AdvisorRule[]>([]);
  const [pattern, setPattern] = createSignal('');
  const [riskLevel, setRiskLevel] = createSignal<RiskLevelView>('medium');
  const [action, setAction] = createSignal<AdvisorRuleAction>('hold');
  const [reason, setReason] = createSignal('');
  const [validationError, setValidationError] = createSignal(false);
  const [saving, setSaving] = createSignal(false);

  const [loaded] = createResource(async () => {
    const list = await loadAdvisorRules(props.host);
    setRules(list);
    return list;
  });

  const riskOptions = (): SelectOption<RiskLevelView>[] => [
    { value: 'low', label: props.host.ui.t('ui_risk_low') },
    { value: 'medium', label: props.host.ui.t('ui_risk_medium') },
    { value: 'high', label: props.host.ui.t('ui_risk_high') },
  ];

  const actionOptions = (): SelectOption<AdvisorRuleAction>[] => [
    { value: 'warn', label: props.host.ui.t('ui_rule_action_warn') },
    { value: 'hold', label: props.host.ui.t('ui_rule_action_hold') },
  ];

  const persist = async (next: AdvisorRule[]) => {
    setSaving(true);
    try {
      await saveAdvisorRules(props.host, next);
      setRules(next);
      setValidationError(false);
      props.host.ui.toast('ui_rule_saved');
    } finally {
      setSaving(false);
    }
  };

  const onAddRule = async () => {
    const candidate: AdvisorRule = {
      id: `rule-${Date.now()}-${rules().length + 1}`,
      toolPattern: pattern().trim(),
      riskLevel: riskLevel(),
      action: action(),
      enabled: true,
      reason: reason().trim(),
    };
    if (!isValidAdvisorRule(candidate)) {
      setValidationError(true);
      return;
    }
    await persist([...rules(), candidate]);
    setPattern('');
    setReason('');
  };

  const onToggleRule = async (ruleId: string, enabled: boolean) => {
    const next = rules().map((r) => (r.id === ruleId ? { ...r, enabled } : r));
    await persist(next);
  };

  const onRemoveRule = async (ruleId: string) => {
    const next = rules().filter((r) => r.id !== ruleId);
    await persist(next);
  };

  const activeRules = () => (loaded.loading ? rules() : rules());

  return (
    <section
      data-testid="advisor-rules-editor"
      aria-label={props.host.ui.t('aria_advisor_rules')}
      class="flex flex-col gap-3"
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('ui_rules_heading')}</Card.Title>
            <Badge variant="accent" size="xs">
              {props.host.ui.t('ui_fail_closed_badge')}
            </Badge>
          </div>
          <Card.Description>
            {props.host.ui.t('ui_rules_hint')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2.5">
          <div class="grid gap-2 sm:grid-cols-2">
            <Input
              data-testid="advisor-rule-pattern"
              value={pattern()}
              placeholder={props.host.ui.t('ui_rule_pattern_placeholder')}
              aria-label={props.host.ui.t('ui_rule_pattern_label')}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                setPattern(e.currentTarget.value)
              }
            />
            <Input
              data-testid="advisor-rule-reason"
              value={reason()}
              placeholder={props.host.ui.t('ui_rule_reason_placeholder')}
              aria-label={props.host.ui.t('ui_rule_reason_label')}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                setReason(e.currentTarget.value)
              }
            />
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <div class="min-w-36 flex-1">
              <Select<SelectOption<RiskLevelView>>
                options={riskOptions()}
                optionValue="value"
                optionTextValue="label"
                value={riskOptions().find((o) => o.value === riskLevel())}
                onChange={(opt: SelectOption<RiskLevelView> | null) => {
                  if (opt) setRiskLevel(opt.value);
                }}
                aria-label={props.host.ui.t('ui_rule_risk_label')}
              >
                <Select.Trigger>
                  <Select.Value<SelectOption<RiskLevelView>>>
                    {(state: {
                      selectedOption: () =>
                        | SelectOption<RiskLevelView>
                        | undefined;
                    }) =>
                      state.selectedOption()?.label ??
                      props.host.ui.t('ui_rule_risk_label')
                    }
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>
            <div class="min-w-44 flex-1">
              <Select<SelectOption<AdvisorRuleAction>>
                options={actionOptions()}
                optionValue="value"
                optionTextValue="label"
                value={actionOptions().find((o) => o.value === action())}
                onChange={(opt: SelectOption<AdvisorRuleAction> | null) => {
                  if (opt) setAction(opt.value);
                }}
                aria-label={props.host.ui.t('ui_rule_action_label')}
              >
                <Select.Trigger>
                  <Select.Value<SelectOption<AdvisorRuleAction>>>
                    {(state: {
                      selectedOption: () =>
                        | SelectOption<AdvisorRuleAction>
                        | undefined;
                    }) =>
                      state.selectedOption()?.label ??
                      props.host.ui.t('ui_rule_action_label')
                    }
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>
            <Button
              variant="primary"
              size="sm"
              disabled={saving()}
              data-testid="advisor-rule-add-btn"
              onClick={onAddRule}
            >
              {props.host.ui.t('ui_rule_add')}
            </Button>
          </div>
          <Show when={validationError()}>
            <p role="alert" class="text-xs text-failure">
              {props.host.ui.t('ui_rule_invalid')}
            </p>
          </Show>
        </Card.Body>
      </Card>

      <Show
        when={activeRules().length > 0}
        fallback={
          <EmptyStatePanel
            centered
            class="py-6"
            description={props.host.ui.t('ui_rule_empty')}
          />
        }
      >
        <ul class="flex flex-col gap-2">
          <For each={activeRules()}>
            {(rule) => (
              <li data-testid={`advisor-rule-row-${rule.id}`}>
                <Card variant="filled">
                  <Card.Body class="flex flex-wrap items-center justify-between gap-2 py-2.5">
                    <div class="flex min-w-0 flex-col gap-1">
                      <div class="flex flex-wrap items-center gap-1.5">
                        <code class="text-xs font-medium text-ink">
                          {rule.toolPattern}
                        </code>
                        <Badge
                          variant={riskBadgeVariant(rule.riskLevel)}
                          size="xs"
                          class={riskBadgeClass(rule.riskLevel)}
                        >
                          {props.host.ui.t(riskLabelKey(rule.riskLevel))}
                        </Badge>
                        <Badge
                          variant="outline"
                          size="xs"
                          class={
                            rule.action === 'hold'
                              ? 'border-warning/40 bg-warning-bg text-warning'
                              : undefined
                          }
                        >
                          {props.host.ui.t(`ui_rule_action_${rule.action}`)}
                        </Badge>
                      </div>
                      <Show when={rule.reason}>
                        {(r) => (
                          <span class="text-xs text-ink-muted">{r()}</span>
                        )}
                      </Show>
                    </div>
                    <div class="flex items-center gap-2">
                      <ToggleSwitch
                        size="sm"
                        checked={rule.enabled}
                        disabled={saving()}
                        aria-label={props.host.ui.t('ui_rule_enabled')}
                        onChange={(checked: boolean) =>
                          onToggleRule(rule.id, checked)
                        }
                      />
                      <Button
                        variant="danger-ghost"
                        size="xs"
                        disabled={saving()}
                        data-testid={`advisor-rule-remove-${rule.id}`}
                        onClick={() => onRemoveRule(rule.id)}
                      >
                        {props.host.ui.t('ui_rule_remove')}
                      </Button>
                    </div>
                  </Card.Body>
                </Card>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

export function ReviewCard(props: ChatCardProps<ReviewStatusResult>) {
  const reviews = () => props.result?.reviews ?? [];

  return (
    <section
      data-testid="action-review-card"
      aria-label={props.host.ui.t('aria_review_card')}
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('card_name')}</Card.Title>
            <Badge variant="secondary" size="xs">
              {String(reviews().length)}
            </Badge>
          </div>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2">
          <Show
            when={reviews().length > 0}
            fallback={
              <p class="text-xs text-ink-muted">
                {props.host.ui.t('ui_no_reviews')}
              </p>
            }
          >
            <ul class="flex flex-col gap-2">
              <For each={reviews()}>
                {(item) => (
                  <li data-testid={`review-row-${item.callId}`}>
                    <Card variant="filled">
                      <Card.Body class="flex flex-col gap-1 py-2">
                        <div class="flex flex-wrap items-center gap-1.5">
                          <span class="font-medium text-ink">
                            {item.toolName}
                          </span>
                          <Badge
                            variant={riskBadgeVariant(item.risk)}
                            size="xs"
                            class={riskBadgeClass(item.risk)}
                          >
                            {props.host.ui.t(riskLabelKey(item.risk))}
                          </Badge>
                          <Badge
                            variant={verdictBadgeVariant(item.effectiveVerdict)}
                            size="xs"
                            class={verdictBadgeClass(item.effectiveVerdict)}
                          >
                            {props.host.ui.t(
                              `ui_effective_${item.effectiveVerdict}`
                            )}
                          </Badge>
                        </div>
                        <Show when={item.reason}>
                          {(r) => (
                            <span class="text-xs text-ink-muted">{r()}</span>
                          )}
                        </Show>
                      </Card.Body>
                    </Card>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </Card.Body>
      </Card>
    </section>
  );
}

export function ApprovalDetailSlot(props: SlotProps<'approval-detail'>) {
  const [diffStyle, setDiffStyle] = createSignal<'unified' | 'split'>(
    'unified'
  );
  const [record] = createResource(
    () =>
      props.props.sessionId
        ? {
            sessionId: props.props.sessionId,
            requestId: props.props.requestId,
          }
        : undefined,
    async (req) => {
      try {
        return await loadReviewForRequest(
          props.host,
          req.sessionId,
          req.requestId
        );
      } catch {
        return null;
      }
    }
  );
  const [rules] = createResource(() => loadAdvisorRules(props.host));
  const failClosed = useHostSetting<boolean>(props.host, 'fail-closed', true);

  const parsedDiff = () =>
    parseSummaryDiff(props.props.summary, props.props.toolName);
  const matchedRules = () =>
    props.props.toolName
      ? evaluateAdvisorRules(rules() ?? [], props.props.toolName)
      : [];
  const effectiveRisk = (): RiskLevelView | null => {
    const fromRecord = record()?.risk ?? null;
    if (fromRecord) return fromRecord;
    const hits = matchedRules();
    if (hits.some((r) => r.riskLevel === 'high')) return 'high';
    if (hits.some((r) => r.riskLevel === 'medium')) return 'medium';
    if (hits.some((r) => r.riskLevel === 'low')) return 'low';
    return null;
  };

  return (
    <section
      data-testid="action-review-approval-detail"
      aria-label={props.host.ui.t('aria_approval_detail')}
      class="flex flex-col gap-2"
    >
      <Card variant="outlined">
        <Card.Header class="py-2.5">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-1.5">
              <Card.Title>{props.host.ui.t('card_name')}</Card.Title>
              <Badge
                variant={riskBadgeVariant(effectiveRisk())}
                size="xs"
                class={riskBadgeClass(effectiveRisk())}
                data-testid="approval-risk-badge"
              >
                {props.host.ui.t(riskLabelKey(effectiveRisk()))}
              </Badge>
              <Show when={record()}>
                {(rec) => (
                  <>
                    <Badge
                      variant={verdictBadgeVariant(rec().hostVerdict)}
                      size="xs"
                      class={verdictBadgeClass(rec().hostVerdict)}
                    >
                      {props.host.ui.t('ui_host_verdict_label')}:{' '}
                      {props.host.ui.t(`ui_effective_${rec().hostVerdict}`)}
                    </Badge>
                    <Badge
                      variant={verdictBadgeVariant(rec().effectiveVerdict)}
                      size="xs"
                      class={verdictBadgeClass(rec().effectiveVerdict)}
                    >
                      {props.host.ui.t('ui_effective_verdict_label')}:{' '}
                      {props.host.ui.t(
                        `ui_effective_${rec().effectiveVerdict}`
                      )}
                    </Badge>
                  </>
                )}
              </Show>
            </div>
            <Show when={failClosed.value()}>
              <Badge variant="accent" size="xs">
                {props.host.ui.t('ui_fail_closed_badge')}
              </Badge>
            </Show>
          </div>
          <Card.Description>
            {props.host.ui.t('ui_host_wins_note')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-2 py-2.5">
          <Show when={matchedRules().length > 0}>
            <ul class="flex flex-col gap-1">
              <For each={matchedRules()}>
                {(rule) => (
                  <li class="flex flex-wrap items-center gap-1.5 text-xs text-ink-muted">
                    <Badge
                      variant="outline"
                      size="xs"
                      class={
                        rule.action === 'hold'
                          ? 'border-warning/40 bg-warning-bg text-warning'
                          : undefined
                      }
                    >
                      {props.host.ui.t(`ui_rule_action_${rule.action}`)}
                    </Badge>
                    <span>
                      {props.host.ui.t('ui_rule_matched', {
                        pattern: rule.toolPattern,
                      })}
                    </span>
                    <Show when={rule.reason}>
                      {(r) => <span>({r()})</span>}
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <Show
            when={parsedDiff()}
            fallback={
              <p class="text-xs text-ink-muted" data-testid="approval-summary">
                {props.props.summary}
              </p>
            }
          >
            {(diff) => (
              <div class="flex flex-col gap-1.5" data-testid="approval-diff">
                <div class="flex items-center justify-between gap-2">
                  <span class="text-xs font-medium text-ink">
                    {props.host.ui.t('ui_diff_heading')}
                  </span>
                </div>
                <DiffView.Root
                  patch={diff().patch}
                  diffStyle={diffStyle()}
                  files={[
                    {
                      path: diff().path,
                      kind: diff().kind,
                      additions: diff().additions,
                      deletions: diff().deletions,
                      binary: false,
                      patchOmitted: false,
                    },
                  ]}
                >
                  <div class="mb-1 flex justify-end">
                    <DiffView.StyleToggle
                      value={diffStyle()}
                      onChange={setDiffStyle}
                    />
                  </div>
                  <DiffView.Stack />
                </DiffView.Root>
              </div>
            )}
          </Show>
        </Card.Body>
      </Card>
    </section>
  );
}

export function ReviewPanel(props: ComponentProps) {
  const [tab, setTab] = createSignal<'reviews' | 'rules'>('reviews');
  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [items, { refetch }] = createResource(sessionId, (sid) =>
    loadReviews(props.host, sid)
  );

  const sid = sessionId();
  if (sid) {
    const unsub = subscribeRefresh(sid, async () => {
      await refetch();
    });
    onCleanup(unsub);
  }

  return (
    <section
      data-testid="action-review-panel"
      aria-label={props.host.ui.t('aria_review_panel')}
      class="flex flex-col gap-3 p-3"
    >
      <header class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="text-base font-semibold text-ink">
          {props.host.ui.t('panel_review')}
        </h2>
        <Badge variant="accent" size="xs">
          {props.host.ui.t('ui_fail_closed_badge')}
        </Badge>
      </header>
      <p class="text-xs text-ink-muted">
        {props.host.ui.t('ui_host_wins_note')}
      </p>
      <Tabs
        aria-label={props.host.ui.t('panel_review')}
        size="sm"
        value={tab()}
        onChange={(next: 'reviews' | 'rules') => setTab(next)}
        options={[
          {
            value: 'reviews',
            label: props.host.ui.t('ui_tab_reviews'),
            count: (items() ?? []).length,
          },
          { value: 'rules', label: props.host.ui.t('ui_tab_rules') },
        ]}
      />
      <Show
        when={tab() === 'reviews'}
        fallback={
          <AdvisorRulesEditor host={props.host} target={props.target} />
        }
      >
        <Show
          when={(items() ?? []).length > 0}
          fallback={
            <EmptyStatePanel
              centered
              class="py-6"
              description={props.host.ui.t('ui_no_reviews')}
            />
          }
        >
          <ul class="flex flex-col gap-2">
            <For each={items() ?? []}>
              {(item) => (
                <li>
                  <Card variant="filled">
                    <Card.Body class="flex flex-col gap-1 py-2.5">
                      <div class="flex flex-wrap items-center gap-1.5">
                        <strong class="text-sm text-ink">
                          {item.toolName}
                        </strong>
                        <Badge
                          variant={riskBadgeVariant(item.risk)}
                          size="xs"
                          class={riskBadgeClass(item.risk)}
                        >
                          {props.host.ui.t(riskLabelKey(item.risk))}
                        </Badge>
                        <Badge
                          variant={verdictBadgeVariant(item.effectiveVerdict)}
                          size="xs"
                          class={verdictBadgeClass(item.effectiveVerdict)}
                        >
                          {props.host.ui.t(
                            `ui_effective_${item.effectiveVerdict}`
                          )}
                        </Badge>
                      </div>
                      <Show when={item.reason}>
                        {(r) => (
                          <span class="text-xs text-ink-muted">{r()}</span>
                        )}
                      </Show>
                    </Card.Body>
                  </Card>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </Show>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const mode = useHostSetting<string>(props.host, 'mode', 'recommend');
  const scope = useHostSetting<string>(
    props.host,
    'reviewed-tools',
    'write-and-external'
  );
  const failClosed = useHostSetting<boolean>(props.host, 'fail-closed', true);

  const modeOptions = (): SelectOption<string>[] => [
    {
      value: 'recommend',
      label: props.host.ui.t('setting_mode_recommend'),
    },
    {
      value: 'recommend-and-hold',
      label: props.host.ui.t('setting_mode_hold'),
    },
  ];

  const scopeOptions = (): SelectOption<string>[] => [
    {
      value: 'write-and-external',
      label: props.host.ui.t('setting_reviewed-tools_write'),
    },
    {
      value: 'all',
      label: props.host.ui.t('setting_reviewed-tools_all'),
    },
  ];

  return (
    <section
      data-testid="action-review-settings"
      aria-label={props.host.ui.t('aria_settings_page')}
      class="flex flex-col gap-3"
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
            <Badge variant="secondary" size="xs">
              {String(MAX_ADVISOR_TIMEOUT_MS)} ms
            </Badge>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_mode_label')}
            </span>
            <Select<SelectOption<string>>
              options={modeOptions()}
              optionValue="value"
              optionTextValue="label"
              value={modeOptions().find((o) => o.value === mode.value())}
              onChange={(opt: SelectOption<string> | null) => {
                if (opt) void mode.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_mode_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<string>>>
                  {(state: {
                    selectedOption: () => SelectOption<string> | undefined;
                  }) => state.selectedOption()?.label ?? mode.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_reviewed-tools_label')}
            </span>
            <Select<SelectOption<string>>
              options={scopeOptions()}
              optionValue="value"
              optionTextValue="label"
              value={scopeOptions().find((o) => o.value === scope.value())}
              onChange={(opt: SelectOption<string> | null) => {
                if (opt) void scope.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_reviewed-tools_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<string>>>
                  {(state: {
                    selectedOption: () => SelectOption<string> | undefined;
                  }) => state.selectedOption()?.label ?? scope.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <ToggleSwitch
            size="md"
            checked={failClosed.value()}
            label={props.host.ui.t('setting_fail-closed_label')}
            onChange={(checked: boolean) => void failClosed.set(checked)}
          />
        </Card.Body>
      </Card>

      <AdvisorRulesEditor host={props.host} target={props.target} />
    </section>
  );
}
