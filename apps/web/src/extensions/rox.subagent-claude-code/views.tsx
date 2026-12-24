// SolidJS UI contributions for `rox.subagent-claude-code`.

import type {
  ChatCardProps,
  ComponentProps,
  SlotProps,
} from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Select,
  Slider,
  Spinner,
  Tabs,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, onCleanup, Show } from 'solid-js';
import {
  type DelegationView,
  decideApproval,
  isValidClaudeExecutable,
  loadStreamEvents,
  requestCancelDelegation,
  requestPauseDelegation,
} from './model';
import { subscribeRefresh } from './refresh';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

function stopReasonVariant(
  reason: DelegationView['stopReason']
): 'success' | 'accent' | 'outline' | 'secondary' {
  if (reason === 'completed') return 'success';
  if (reason === 'running') return 'accent';
  if (reason === 'error') return 'outline';
  return 'secondary';
}

function stopReasonClass(
  reason: DelegationView['stopReason']
): string | undefined {
  if (reason === 'error') return 'border-failure/40 bg-failure-bg text-failure';
  return undefined;
}

export function ProviderIconSlot(props: SlotProps<'provider-icon'>) {
  return (
    <Badge
      variant="accent"
      size="xs"
      data-testid="claude-provider-icon"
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
        stroke-width="1.75"
      >
        <path d="M8 2.5L13 8L8 13.5L3 8Z" />
        <circle cx="8" cy="8" r="1.5" fill="currentColor" stroke="none" />
      </svg>
      <span>CC</span>
    </Badge>
  );
}

export function DelegationCard(props: ChatCardProps<DelegationView>) {
  const [activeTab, setActiveTab] = createSignal<'output' | 'stream'>('output');
  const [cancelling, setCancelling] = createSignal(false);
  const [paused, setPaused] = createSignal(Boolean(props.result?.paused));
  const [approvalStatus, setApprovalStatus] = createSignal<
    'pending' | 'approved' | 'denied' | null
  >(props.result?.pendingApproval?.status ?? null);

  const res = () => props.result;
  const [loadedStream, { refetch: refetchStream }] = createResource(
    () => res()?.delegationId,
    (id) => loadStreamEvents(props.host, id)
  );

  const sid = res()?.actingSessionId;
  if (sid) {
    const unsub = subscribeRefresh(sid, async () => {
      await refetchStream();
    });
    onCleanup(unsub);
  }

  const streamEvents = () => {
    const inline = res()?.streamEvents ?? [];
    const fetched = loadedStream() ?? [];
    return inline.length >= fetched.length ? inline : fetched;
  };

  const onCancel = async () => {
    if (!res()?.delegationId || cancelling()) return;
    setCancelling(true);
    try {
      await requestCancelDelegation(props.host, res().delegationId);
      props.host.ui.toast('ui_cancel_requested');
    } finally {
      setCancelling(false);
    }
  };

  const onTogglePause = async () => {
    if (!res()?.delegationId) return;
    const next = !paused();
    await requestPauseDelegation(props.host, res().delegationId, next);
    setPaused(next);
    props.host.ui.toast('ui_pause_requested');
  };

  const onApprovalDecision = async (decision: 'approve' | 'deny') => {
    const approval = res()?.pendingApproval;
    if (!approval || !res()?.delegationId) return;
    const status = await decideApproval(
      props.host,
      res().delegationId,
      approval.requestId,
      decision
    );
    setApprovalStatus(status);
    props.host.ui.toast('ui_approval_recorded');
  };

  const currentApprovalStatus = () =>
    approvalStatus() ?? res()?.pendingApproval?.status ?? null;

  return (
    <section
      data-testid="claude-delegation-card"
      aria-label={props.host.ui.t('aria_delegation_card')}
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2">
              <ProviderIconSlot
                host={props.host}
                slot="provider-icon"
                props={{ provider: 'claude-code' }}
              />
              <Card.Title>{props.host.ui.t('card_name')}</Card.Title>
              <Badge
                variant={stopReasonVariant(res().stopReason)}
                size="xs"
                class={stopReasonClass(res().stopReason)}
                data-testid="claude-status"
              >
                <Show when={res().stopReason === 'running'}>
                  <Spinner class="size-3" />
                </Show>
                {props.host.ui.t(`ui_status_${res().stopReason}`)}
              </Badge>
              <Show when={paused()}>
                <Badge
                  variant="outline"
                  size="xs"
                  class="border-warning/40 bg-warning-bg text-warning"
                >
                  {props.host.ui.t('ui_paused_badge')}
                </Badge>
              </Show>
            </div>
            <Show when={res().stopReason === 'running'}>
              <div class="flex items-center gap-1.5">
                <Button
                  variant="secondary"
                  size="xs"
                  data-testid="claude-pause-btn"
                  onClick={onTogglePause}
                >
                  {paused()
                    ? props.host.ui.t('ui_resume')
                    : props.host.ui.t('ui_pause')}
                </Button>
                <Button
                  variant="danger-ghost"
                  size="xs"
                  disabled={cancelling()}
                  data-testid="claude-cancel-btn"
                  aria-label={props.host.ui.t('aria_cancel_delegation')}
                  onClick={onCancel}
                >
                  {props.host.ui.t('ui_cancel')}
                </Button>
              </div>
            </Show>
          </div>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <Show when={res().pendingApproval}>
            {(approval) => (
              <Card
                variant="filled"
                data-testid="claude-approval-card"
                aria-label={props.host.ui.t('aria_approval_card')}
              >
                <Card.Body class="flex flex-col gap-2 py-2.5">
                  <div class="flex flex-wrap items-center justify-between gap-2">
                    <span class="text-xs font-medium text-ink">
                      {props.host.ui.t('ui_approval_heading')}:{' '}
                      {approval().toolName}
                    </span>
                    <Badge
                      variant={
                        currentApprovalStatus() === 'approved'
                          ? 'success'
                          : 'outline'
                      }
                      size="xs"
                      class={
                        currentApprovalStatus() === 'denied'
                          ? 'border-failure/40 bg-failure-bg text-failure'
                          : currentApprovalStatus() === 'pending'
                            ? 'border-warning/40 bg-warning-bg text-warning'
                            : undefined
                      }
                    >
                      {currentApprovalStatus() === 'approved'
                        ? props.host.ui.t('ui_approval_approved')
                        : currentApprovalStatus() === 'denied'
                          ? props.host.ui.t('ui_approval_denied')
                          : (approval().risk ?? 'medium')}
                    </Badge>
                  </div>
                  <p class="text-xs text-ink-muted">{approval().summary}</p>
                  <Show
                    when={
                      currentApprovalStatus() === 'pending' &&
                      res().stopReason === 'running'
                    }
                  >
                    <div class="flex items-center gap-2">
                      <Button
                        variant="primary"
                        size="xs"
                        data-testid="claude-approve-btn"
                        onClick={() => void onApprovalDecision('approve')}
                      >
                        {props.host.ui.t('ui_approve')}
                      </Button>
                      <Button
                        variant="danger"
                        size="xs"
                        data-testid="claude-deny-btn"
                        onClick={() => void onApprovalDecision('deny')}
                      >
                        {props.host.ui.t('ui_deny')}
                      </Button>
                    </div>
                  </Show>
                </Card.Body>
              </Card>
            )}
          </Show>

          <Tabs
            aria-label={props.host.ui.t('card_name')}
            size="sm"
            value={activeTab()}
            onChange={(next: 'output' | 'stream') => setActiveTab(next)}
            options={[
              { value: 'output', label: props.host.ui.t('ui_tab_output') },
              {
                value: 'stream',
                label: props.host.ui.t('ui_tab_stream'),
                count: streamEvents().length,
              },
            ]}
          />

          <Show
            when={activeTab() === 'output'}
            fallback={
              <div
                data-testid="claude-stream-log"
                aria-label={props.host.ui.t('aria_stream_log')}
                class="flex flex-col gap-1.5"
              >
                <Show
                  when={streamEvents().length > 0}
                  fallback={
                    <EmptyStatePanel
                      centered
                      class="py-4"
                      description={props.host.ui.t('ui_stream_empty')}
                    />
                  }
                >
                  <ul class="flex max-h-60 flex-col gap-1 overflow-y-auto rounded-lg border border-edge-muted bg-surface p-2 font-mono text-xs text-ink">
                    <For each={streamEvents()}>
                      {(evt) => (
                        <li class="flex flex-wrap items-baseline gap-1.5">
                          <Badge variant="secondary" size="xs">
                            {evt.kind}
                          </Badge>
                          <span class="min-w-0 break-words">{evt.text}</span>
                        </li>
                      )}
                    </For>
                  </ul>
                </Show>
              </div>
            }
          >
            <Show when={res().answer}>
              {(ans) => (
                <pre
                  data-testid="claude-answer"
                  class="overflow-x-auto whitespace-pre-wrap rounded-lg border border-edge-muted bg-surface p-2.5 font-mono text-xs text-ink"
                >
                  {ans()}
                </pre>
              )}
            </Show>
            <Show when={res().diagnostic}>
              {(diag) => (
                <p
                  data-testid="claude-diagnostic"
                  class="text-xs text-ink-muted"
                >
                  {diag()}
                </p>
              )}
            </Show>
          </Show>
        </Card.Body>
      </Card>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const exe = useHostSetting<string>(props.host, 'executable-path', 'claude');
  const model = useHostSetting<string>(props.host, 'model', '');
  const mode = useHostSetting<string>(
    props.host,
    'permission-mode',
    'dont-ask'
  );
  const grace = useHostSetting<number>(props.host, 'dispose-grace-ms', 3000);

  const valid = () => isValidClaudeExecutable(exe.value());

  const modeOptions = (): SelectOption<string>[] => [
    {
      value: 'dont-ask',
      label: props.host.ui.t('setting_permission-mode_dont-ask'),
    },
    {
      value: 'accept-edits',
      label: props.host.ui.t('setting_permission-mode_accept-edits'),
    },
    {
      value: 'auto',
      label: props.host.ui.t('setting_permission-mode_auto'),
    },
    {
      value: 'plan',
      label: props.host.ui.t('setting_permission-mode_plan'),
    },
    {
      value: 'bypass-permissions',
      label: props.host.ui.t('setting_permission-mode_bypass'),
    },
  ];

  return (
    <section
      data-testid="claude-settings-page"
      aria-label={props.host.ui.t('aria_settings_page')}
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex flex-wrap items-center gap-2">
            <ProviderIconSlot
              host={props.host}
              slot="provider-icon"
              props={{ provider: 'claude-code' }}
            />
            <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_executable-path_label')}
            </span>
            <Input
              value={exe.value()}
              aria-label={props.host.ui.t('setting_executable-path_label')}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                void exe.set(e.currentTarget.value)
              }
            />
            <Show when={!valid()}>
              <p role="alert" class="text-xs text-failure">
                {props.host.ui.t('diag_executable_invalid')}
              </p>
            </Show>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_model_label')}
            </span>
            <Input
              value={model.value()}
              placeholder={props.host.ui.t('setting_model_help')}
              aria-label={props.host.ui.t('setting_model_label')}
              onInput={(e: InputEvent & { currentTarget: HTMLInputElement }) =>
                void model.set(e.currentTarget.value)
              }
            />
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('setting_permission-mode_label')}
            </span>
            <Select<SelectOption<string>>
              options={modeOptions()}
              optionValue="value"
              optionTextValue="label"
              value={modeOptions().find((o) => o.value === mode.value())}
              onChange={(opt: SelectOption<string> | null) => {
                if (opt) void mode.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_permission-mode_label')}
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

          <Slider
            minValue={500}
            maxValue={30000}
            step={500}
            value={[Math.max(500, Math.min(30000, grace.value()))]}
            onChange={(vals: number[]) => {
              const next = vals[0];
              if (next !== undefined) void grace.set(next);
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('setting_dispose-grace-ms_label')}
              </Slider.Label>
              <Slider.ValueLabel />
            </div>
            <Slider.Track>
              <Slider.Fill />
              <Slider.Thumb>
                <Slider.Input />
              </Slider.Thumb>
            </Slider.Track>
          </Slider>
        </Card.Body>
      </Card>
    </section>
  );
}
