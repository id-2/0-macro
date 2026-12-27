// SolidJS UI contributions for `rox.provider-antigravity`.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Panel,
  ProgressPill,
  ProgressRing,
  Select,
  Tabs,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, type JSX, Show } from 'solid-js';
import {
  ANTIGRAVITY_MODELS,
  clampFraction,
  classifyQuotaLevel,
  isReasoningEffort,
  isValidAntigravityExecutable,
  loadAntigravityState,
  type ModelOption,
  REASONING_OPTIONS,
  type ReasoningEffort,
  requestCompaction,
  requestSessionFork,
} from './model';

interface ReasoningSelectOption {
  readonly value: ReasoningEffort;
  readonly label: string;
}

function quotaBadgeClass(
  level: ReturnType<typeof classifyQuotaLevel>
): string | undefined {
  if (level === 'critical')
    return 'border-failure/40 bg-failure-bg text-failure-ink';
  if (level === 'warn')
    return 'border-warning/40 bg-warning-bg text-warning-ink';
  return undefined;
}

export function ProviderIconSlot(
  props: SlotProps<'provider-icon'>
): JSX.Element {
  return (
    <Badge
      variant="accent"
      size="xs"
      data-testid="antigravity-provider-icon"
      data-provider={props.props.provider}
      aria-label={props.host.ui.t('aria_provider_icon')}
      class={props.props.class}
    >
      <svg
        aria-hidden="true"
        viewBox="0 0 16 16"
        class="size-3 shrink-0"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
      >
        <path d="M8 2L13 13H3L8 2Z" />
        <circle cx="8" cy="9.5" r="1.4" fill="currentColor" stroke="none" />
      </svg>
      <span>AG</span>
    </Badge>
  );
}

export function AntigravityPanel(props: ComponentProps): JSX.Element {
  const [activeTab, setActiveTab] = createSignal<'quotas' | 'compaction'>(
    'quotas'
  );
  const [actionBusy, setActionBusy] = createSignal(false);

  const modelSetting = useHostSetting<string>(
    props.host,
    'model',
    'gemini-2.5-pro'
  );
  const reasoningSetting = useHostSetting<string>(
    props.host,
    'reasoning-effort',
    'medium'
  );
  const executableSetting = useHostSetting<string>(
    props.host,
    'executable-path',
    'agy'
  );

  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : 'default';

  const [sessionState, { refetch }] = createResource(sessionId, (id) =>
    loadAntigravityState(props.host, id)
  );

  const reasoningOptions = (): ReasoningSelectOption[] =>
    REASONING_OPTIONS.map((value) => ({
      value,
      label: props.host.ui.t(`reasoning_${value}`),
    }));

  const currentReasoning = (): ReasoningEffort => {
    const raw = reasoningSetting.value();
    return isReasoningEffort(raw) ? raw : 'medium';
  };

  const handleCompact = async () => {
    if (actionBusy()) return;
    setActionBusy(true);
    try {
      await requestCompaction(props.host, sessionId());
      props.host.ui.toast('toast_compact_requested');
      await refetch();
    } finally {
      setActionBusy(false);
    }
  };

  const handleFork = async () => {
    if (actionBusy()) return;
    setActionBusy(true);
    try {
      await requestSessionFork(props.host, sessionId());
      props.host.ui.toast('toast_fork_requested');
      await refetch();
    } finally {
      setActionBusy(false);
    }
  };

  const contextRatio = () => {
    const comp = sessionState()?.compaction;
    if (!comp || comp.contextLimitTokens <= 0) return null;
    return Math.max(
      0,
      Math.min(1, comp.contextUsedTokens / comp.contextLimitTokens)
    );
  };

  const exeValid = () =>
    isValidAntigravityExecutable(executableSetting.value());

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="antigravity-panel"
      aria-label={props.host.ui.t('aria_panel')}
    >
      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Card variant="outlined">
          <Card.Header>
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex items-center gap-2">
                <ProviderIconSlot
                  host={props.host}
                  slot="provider-icon"
                  props={{
                    provider: 'antigravity',
                    model: modelSetting.value(),
                  }}
                />
                <Card.Title>{props.host.ui.t('panel_antigravity')}</Card.Title>
              </div>
              <Badge
                variant={
                  sessionState()?.runtimeConnected ? 'success' : 'outline'
                }
                size="xs"
                class={
                  sessionState()?.runtimeConnected
                    ? undefined
                    : 'border-warning/40 bg-warning-bg text-warning-ink'
                }
                data-testid="antigravity-runtime-badge"
              >
                {sessionState()?.runtimeConnected
                  ? props.host.ui.t('status_connected')
                  : props.host.ui.t('status_detached')}
              </Badge>
            </div>
            <Card.Description>
              {props.host.ui.t('card_summary')}
            </Card.Description>
          </Card.Header>
          <Card.Body class="flex flex-col gap-3">
            <Show when={!exeValid()}>
              <p
                role="alert"
                class="text-xs text-failure-ink"
                data-testid="antigravity-exe-error"
              >
                {props.host.ui.t('diag_executable_invalid')}
              </p>
            </Show>

            <div class="flex flex-col gap-1">
              <span class="text-xs font-medium text-ink">
                {props.host.ui.t('setting_model_label')}
              </span>
              <Select<ModelOption>
                options={[...ANTIGRAVITY_MODELS]}
                optionValue="value"
                optionTextValue="label"
                value={ANTIGRAVITY_MODELS.find(
                  (opt) => opt.value === modelSetting.value()
                )}
                aria-label={props.host.ui.t('setting_model_label')}
                data-testid="antigravity-model-select"
                onChange={(opt: ModelOption | null) => {
                  if (opt) void modelSetting.set(opt.value);
                }}
              >
                <Select.Trigger>
                  <Select.Value<ModelOption>>
                    {(state: {
                      selectedOption: () => ModelOption | undefined;
                    }) => state.selectedOption()?.label ?? modelSetting.value()}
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
                {props.host.ui.t('setting_reasoning_label')}
              </span>
              <Select<ReasoningSelectOption>
                options={reasoningOptions()}
                optionValue="value"
                optionTextValue="label"
                value={reasoningOptions().find(
                  (opt) => opt.value === currentReasoning()
                )}
                aria-label={props.host.ui.t('setting_reasoning_label')}
                data-testid="antigravity-reasoning-select"
                onChange={(opt: ReasoningSelectOption | null) => {
                  if (opt) void reasoningSetting.set(opt.value);
                }}
              >
                <Select.Trigger>
                  <Select.Value<ReasoningSelectOption>>
                    {(state: {
                      selectedOption: () => ReasoningSelectOption | undefined;
                    }) =>
                      state.selectedOption()?.label ??
                      props.host.ui.t(`reasoning_${currentReasoning()}`)
                    }
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>
          </Card.Body>
        </Card>

        <Tabs
          aria-label={props.host.ui.t('aria_tabs')}
          size="xs"
          value={activeTab()}
          onChange={(next: 'quotas' | 'compaction') => setActiveTab(next)}
          options={[
            { value: 'quotas', label: props.host.ui.t('tab_quotas') },
            { value: 'compaction', label: props.host.ui.t('tab_compaction') },
          ]}
        />

        <Show
          when={activeTab() === 'quotas'}
          fallback={
            <Card variant="outlined" data-testid="antigravity-compaction-card">
              <Card.Body class="flex flex-col gap-3 p-3 text-xs">
                <div class="flex items-center justify-between gap-2">
                  <div class="flex items-center gap-2">
                    <ProgressRing size="md" fraction={contextRatio()} />
                    <div class="flex flex-col">
                      <span class="font-medium text-ink">
                        {props.host.ui.t('label_context_usage')}
                      </span>
                      <span class="text-ink-muted tabular-nums">
                        {props.host.ui.t('value_tokens_ratio', {
                          used:
                            sessionState()?.compaction.contextUsedTokens ?? 0,
                          limit:
                            sessionState()?.compaction.contextLimitTokens ??
                            200000,
                        })}
                      </span>
                    </div>
                  </div>
                  <Badge variant="secondary" size="xs">
                    {props.host.ui.t(
                      `compaction_${sessionState()?.compaction.state ?? 'idle'}`
                    )}
                  </Badge>
                </div>

                <div class="flex flex-wrap items-center gap-2 text-ink-muted">
                  <span>
                    {props.host.ui.t('label_fork_count', {
                      count: sessionState()?.compaction.forkCount ?? 0,
                    })}
                  </span>
                  <Show when={sessionState()?.compaction.forkedFromSessionId}>
                    {(parent) => (
                      <span>
                        {props.host.ui.t('label_forked_from', {
                          sessionId: parent(),
                        })}
                      </span>
                    )}
                  </Show>
                </div>

                <div class="flex items-center gap-2">
                  <Button
                    variant="secondary"
                    size="xs"
                    disabled={actionBusy()}
                    data-testid="antigravity-compact-btn"
                    onClick={() => void handleCompact()}
                  >
                    {props.host.ui.t('action_compact')}
                  </Button>
                  <Button
                    variant="outline"
                    size="xs"
                    disabled={actionBusy()}
                    data-testid="antigravity-fork-btn"
                    onClick={() => void handleFork()}
                  >
                    {props.host.ui.t('action_fork')}
                  </Button>
                </div>
              </Card.Body>
            </Card>
          }
        >
          <Show
            when={(sessionState()?.quotas ?? []).length > 0}
            fallback={
              <EmptyStatePanel
                centered
                description={props.host.ui.t('empty_quotas')}
              />
            }
          >
            <div
              class="flex flex-col gap-2"
              data-testid="antigravity-quota-list"
            >
              <For each={sessionState()?.quotas ?? []}>
                {(window) => {
                  const level = () => classifyQuotaLevel(window.usedPercent);
                  return (
                    <Card
                      variant="outlined"
                      data-testid={`antigravity-quota-${window.id}`}
                    >
                      <Card.Body class="flex items-center justify-between gap-2 p-2.5 text-xs">
                        <div class="flex items-center gap-2">
                          <ProgressRing
                            size="sm"
                            fraction={clampFraction(window.usedPercent)}
                          />
                          <div class="flex flex-col">
                            <span class="font-medium text-ink">
                              {props.host.ui.t(`quota_window_${window.id}`)}
                            </span>
                            <Show when={window.resetsAt}>
                              {(reset) => (
                                <span class="text-ink-muted">
                                  {props.host.ui.t('value_resets', {
                                    time: reset(),
                                  })}
                                </span>
                              )}
                            </Show>
                          </div>
                        </div>
                        <Show
                          when={window.usedPercent !== null}
                          fallback={
                            <Badge variant="outline" size="xs">
                              {props.host.ui.t('value_unknown')}
                            </Badge>
                          }
                        >
                          <div class="flex items-center gap-1.5">
                            <Badge
                              variant={
                                level() === 'normal' ? 'success' : 'outline'
                              }
                              size="xs"
                              class={quotaBadgeClass(level())}
                            >
                              {props.host.ui.t(`level_${level()}`)}
                            </Badge>
                            <ProgressPill
                              value={window.usedPercent as number}
                              max={100}
                              label={props.host.ui.t('value_used_pct', {
                                percent: window.usedPercent as number,
                              })}
                              size="xs"
                              data-testid={`antigravity-quota-pill-${window.id}`}
                            />
                          </div>
                        </Show>
                      </Card.Body>
                    </Card>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
