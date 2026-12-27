// SolidJS UI contributions for `rox.provider-pi`.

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
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, type JSX, Show } from 'solid-js';
import {
  COMPACTION_STRATEGIES,
  type CompactionStrategy,
  compactionSavingsPercent,
  isCompactionStrategy,
  isValidPiExecutable,
  loadPiState,
  requestPiCancel,
  requestPiCompaction,
  requestPiPause,
} from './model';

interface StrategyOption {
  readonly value: CompactionStrategy;
  readonly label: string;
}

function strategyLabelKey(strategy: CompactionStrategy): string {
  if (strategy === 'preserve-recent') return 'strategy_preserve_recent';
  return `strategy_${strategy}`;
}

export function ProviderIconSlot(
  props: SlotProps<'provider-icon'>
): JSX.Element {
  return (
    <Badge
      variant="accent"
      size="xs"
      data-testid="pi-provider-icon"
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
        <path d="M3 4.5H13M6 4.5V12.5M10.5 4.5V11C10.5 11.8 11 12.5 12 12.5" />
      </svg>
      <span>PI</span>
    </Badge>
  );
}

export function PiPanel(props: ComponentProps): JSX.Element {
  const [activeTab, setActiveTab] = createSignal<'edits' | 'compaction'>(
    'edits'
  );
  const [pausedOverride, setPausedOverride] = createSignal<boolean | null>(
    null
  );

  const exeSetting = useHostSetting<string>(
    props.host,
    'executable-path',
    'pi'
  );
  const strategySetting = useHostSetting<string>(
    props.host,
    'compaction-strategy',
    'auto'
  );
  const editsSetting = useHostSetting<boolean>(
    props.host,
    'allow-message-edits',
    true
  );

  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : 'default';

  const [state, { refetch }] = createResource(sessionId, (id) =>
    loadPiState(props.host, id)
  );

  const currentStrategy = (): CompactionStrategy => {
    const raw = strategySetting.value();
    return isCompactionStrategy(raw) ? raw : 'auto';
  };

  const strategyOptions = (): StrategyOption[] =>
    COMPACTION_STRATEGIES.map((value) => ({
      value,
      label: props.host.ui.t(strategyLabelKey(value)),
    }));

  const isPaused = () => pausedOverride() ?? Boolean(state()?.paused);
  const savingsPct = () => {
    const comp = state()?.compaction;
    return comp ? compactionSavingsPercent(comp) : null;
  };
  const exeValid = () => isValidPiExecutable(exeSetting.value());

  const handleCompact = async () => {
    await requestPiCompaction(props.host, sessionId(), currentStrategy());
    props.host.ui.toast('toast_compact_requested');
    await refetch();
  };

  const handleTogglePause = async () => {
    const next = !isPaused();
    await requestPiPause(props.host, sessionId(), next);
    setPausedOverride(next);
    props.host.ui.toast('toast_control_updated');
  };

  const handleCancel = async () => {
    await requestPiCancel(props.host, sessionId());
    props.host.ui.toast('toast_cancel_requested');
  };

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="pi-panel"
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
                  props={{ provider: 'pi' }}
                />
                <Card.Title>{props.host.ui.t('panel_pi')}</Card.Title>
              </div>
              <Badge
                variant={state()?.runtimeConnected ? 'success' : 'outline'}
                size="xs"
                class={
                  state()?.runtimeConnected
                    ? undefined
                    : 'border-warning/40 bg-warning-bg text-warning-ink'
                }
                data-testid="pi-runtime-badge"
              >
                {state()?.runtimeConnected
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
              <p role="alert" class="text-xs text-failure-ink">
                {props.host.ui.t('diag_executable_invalid')}
              </p>
            </Show>

            <ToggleSwitch
              size="sm"
              checked={Boolean(editsSetting.value())}
              label={props.host.ui.t('setting_allow_edits_label')}
              onChange={(next: boolean) => void editsSetting.set(next)}
            />

            <div class="flex flex-col gap-1">
              <span class="text-xs font-medium text-ink">
                {props.host.ui.t('setting_compaction_strategy_label')}
              </span>
              <Select<StrategyOption>
                options={strategyOptions()}
                optionValue="value"
                optionTextValue="label"
                value={strategyOptions().find(
                  (opt) => opt.value === currentStrategy()
                )}
                aria-label={props.host.ui.t(
                  'setting_compaction_strategy_label'
                )}
                data-testid="pi-strategy-select"
                onChange={(opt: StrategyOption | null) => {
                  if (opt) void strategySetting.set(opt.value);
                }}
              >
                <Select.Trigger>
                  <Select.Value<StrategyOption>>
                    {(s: {
                      selectedOption: () => StrategyOption | undefined;
                    }) =>
                      s.selectedOption()?.label ??
                      props.host.ui.t(strategyLabelKey(currentStrategy()))
                    }
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>

            <div class="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                size="xs"
                data-testid="pi-compact-btn"
                onClick={() => void handleCompact()}
              >
                {props.host.ui.t('action_compact')}
              </Button>
              <Button
                variant="outline"
                size="xs"
                data-testid="pi-pause-btn"
                onClick={() => void handleTogglePause()}
              >
                {isPaused()
                  ? props.host.ui.t('action_resume')
                  : props.host.ui.t('action_pause')}
              </Button>
              <Button
                variant="danger-ghost"
                size="xs"
                data-testid="pi-cancel-btn"
                onClick={() => void handleCancel()}
              >
                {props.host.ui.t('action_cancel')}
              </Button>
            </div>
          </Card.Body>
        </Card>

        <Tabs
          aria-label={props.host.ui.t('aria_tabs')}
          size="xs"
          value={activeTab()}
          onChange={(next: 'edits' | 'compaction') => setActiveTab(next)}
          options={[
            {
              value: 'edits',
              label: props.host.ui.t('tab_edits'),
              count: state()?.edits.length ?? 0,
            },
            { value: 'compaction', label: props.host.ui.t('tab_compaction') },
          ]}
        />

        <Show
          when={activeTab() === 'edits'}
          fallback={
            <Card variant="outlined" data-testid="pi-compaction-card">
              <Card.Body class="flex items-center justify-between gap-2 p-2.5 text-xs">
                <div class="flex items-center gap-2">
                  <ProgressRing
                    size="md"
                    fraction={
                      savingsPct() === null
                        ? null
                        : (savingsPct() as number) / 100
                    }
                  />
                  <div class="flex flex-col">
                    <span class="font-medium text-ink">
                      {props.host.ui.t('label_compaction_savings')}
                    </span>
                    <span class="text-ink-muted tabular-nums">
                      {props.host.ui.t('value_tokens_transition', {
                        before: state()?.compaction.tokensBefore ?? 0,
                        after: state()?.compaction.tokensAfter ?? 0,
                      })}
                    </span>
                  </div>
                </div>
                <Show
                  when={savingsPct() !== null}
                  fallback={
                    <Badge variant="outline" size="xs">
                      {props.host.ui.t('value_none')}
                    </Badge>
                  }
                >
                  <ProgressPill
                    value={savingsPct() as number}
                    max={100}
                    label={props.host.ui.t('value_saved_pct', {
                      percent: savingsPct() as number,
                    })}
                    size="xs"
                    data-testid="pi-savings-pill"
                  />
                </Show>
              </Card.Body>
            </Card>
          }
        >
          <Card variant="outlined" data-testid="pi-edits-card">
            <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
              <Show
                when={(state()?.edits ?? []).length > 0}
                fallback={
                  <EmptyStatePanel
                    centered
                    description={props.host.ui.t('empty_edits')}
                  />
                }
              >
                <ul class="flex flex-col gap-1.5">
                  <For each={state()?.edits ?? []}>
                    {(rev) => (
                      <li class="flex flex-col gap-0.5 rounded-lg border border-edge-muted bg-surface p-2">
                        <div class="flex items-center justify-between gap-2">
                          <span class="font-mono text-ink">
                            {rev.messageId}
                          </span>
                          <Badge variant="secondary" size="xs">
                            {props.host.ui.t('value_revision', {
                              rev: rev.revision,
                            })}
                          </Badge>
                        </div>
                        <span class="text-ink-muted">{rev.summary}</span>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </Card.Body>
          </Card>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
