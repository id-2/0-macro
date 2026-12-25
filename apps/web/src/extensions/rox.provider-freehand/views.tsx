// SolidJS UI contributions for `rox.provider-freehand`.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  ProgressPill,
  Slider,
  Tabs,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, type JSX, Show } from 'solid-js';
import {
  clampStreamLimit,
  type FreehandConnectionState,
  isValidFreehandExecutable,
  isValidProtocolVersion,
  loadFreehandState,
  requestFreehandCancel,
  requestFreehandPause,
  requestFreehandProbe,
} from './model';

function connectionBadgeClass(
  state: FreehandConnectionState
): string | undefined {
  if (state === 'error')
    return 'border-failure/40 bg-failure-bg text-failure-ink';
  if (state === 'degraded' || state === 'detached') {
    return 'border-warning/40 bg-warning-bg text-warning-ink';
  }
  return undefined;
}

export function ProviderIconSlot(
  props: SlotProps<'provider-icon'>
): JSX.Element {
  return (
    <Badge
      variant="accent"
      size="xs"
      data-testid="freehand-provider-icon"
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
        <circle cx="8" cy="8" r="5" />
        <path d="M5.5 8H10.5M8 5.5V10.5" />
      </svg>
      <span>FH</span>
    </Badge>
  );
}

export function FreehandPanel(props: ComponentProps): JSX.Element {
  const [activeTab, setActiveTab] = createSignal<'diagnostics' | 'stream'>(
    'diagnostics'
  );
  const [pausedOverride, setPausedOverride] = createSignal<boolean | null>(
    null
  );

  const protocolSetting = useHostSetting<string>(
    props.host,
    'acp-protocol-version',
    '1'
  );
  const executableSetting = useHostSetting<string>(
    props.host,
    'executable-path',
    'freehand'
  );
  const bufferSetting = useHostSetting<number>(
    props.host,
    'stream-buffer-limit',
    100
  );

  const sessionId = () =>
    props.target?.type === 'agent-session' ? props.target.id : 'default';

  const [state, { refetch }] = createResource(sessionId, (id) =>
    loadFreehandState(props.host, id)
  );

  const isPaused = () => pausedOverride() ?? Boolean(state()?.paused);
  const connection = (): FreehandConnectionState =>
    state()?.connection ?? 'detached';
  const exeValid = () => isValidFreehandExecutable(executableSetting.value());
  const protocolValid = () => isValidProtocolVersion(protocolSetting.value());
  const bufferLimit = () => clampStreamLimit(bufferSetting.value());

  const handleTogglePause = async () => {
    const next = !isPaused();
    await requestFreehandPause(props.host, sessionId(), next);
    setPausedOverride(next);
    props.host.ui.toast('toast_control_updated');
  };

  const handleCancel = async () => {
    await requestFreehandCancel(props.host, sessionId());
    props.host.ui.toast('toast_cancel_requested');
  };

  const handleProbe = async () => {
    await requestFreehandProbe(props.host, sessionId());
    props.host.ui.toast('toast_probe_requested');
    await refetch();
  };

  return (
    <Panel
      class="text-sm text-ink"
      data-testid="freehand-panel"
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
                  props={{ provider: 'freehand' }}
                />
                <Card.Title>{props.host.ui.t('panel_freehand')}</Card.Title>
              </div>
              <Badge
                variant={connection() === 'connected' ? 'success' : 'outline'}
                size="xs"
                class={connectionBadgeClass(connection())}
                data-testid="freehand-connection-badge"
              >
                {props.host.ui.t(`status_${connection()}`)}
              </Badge>
            </div>
            <Card.Description>
              {props.host.ui.t('card_summary')}
            </Card.Description>
          </Card.Header>
          <Card.Body class="flex flex-col gap-3">
            <div class="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                size="xs"
                data-testid="freehand-probe-btn"
                onClick={() => void handleProbe()}
              >
                {props.host.ui.t('action_probe')}
              </Button>
              <Button
                variant="outline"
                size="xs"
                data-testid="freehand-pause-btn"
                onClick={() => void handleTogglePause()}
              >
                {isPaused()
                  ? props.host.ui.t('action_resume')
                  : props.host.ui.t('action_pause')}
              </Button>
              <Button
                variant="danger-ghost"
                size="xs"
                data-testid="freehand-cancel-btn"
                onClick={() => void handleCancel()}
              >
                {props.host.ui.t('action_cancel')}
              </Button>
            </div>

            <div class="flex flex-col gap-1">
              <span class="text-xs font-medium text-ink">
                {props.host.ui.t('setting_protocol_label')}
              </span>
              <Input
                value={protocolSetting.value()}
                aria-label={props.host.ui.t('setting_protocol_label')}
                data-testid="freehand-protocol-input"
                onInput={(
                  e: InputEvent & { currentTarget: HTMLInputElement }
                ) => void protocolSetting.set(e.currentTarget.value)}
              />
              <Show when={!protocolValid()}>
                <p role="alert" class="text-xs text-failure-ink">
                  {props.host.ui.t('diag_protocol_invalid')}
                </p>
              </Show>
            </div>

            <Show when={!exeValid()}>
              <p role="alert" class="text-xs text-failure-ink">
                {props.host.ui.t('diag_executable_invalid')}
              </p>
            </Show>

            <Slider
              minValue={10}
              maxValue={500}
              step={10}
              value={[bufferLimit()]}
              aria-label={props.host.ui.t('setting_stream_limit_label')}
              onChange={(vals: number[]) => {
                const next = vals[0];
                if (next !== undefined) void bufferSetting.set(next);
              }}
            >
              <div class="flex items-center justify-between text-xs text-ink-muted">
                <Slider.Label>
                  {props.host.ui.t('setting_stream_limit_label')}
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

        <Tabs
          aria-label={props.host.ui.t('aria_tabs')}
          size="xs"
          value={activeTab()}
          onChange={(next: 'diagnostics' | 'stream') => setActiveTab(next)}
          options={[
            {
              value: 'diagnostics',
              label: props.host.ui.t('tab_diagnostics'),
            },
            {
              value: 'stream',
              label: props.host.ui.t('tab_stream'),
              count: state()?.stream.length ?? 0,
            },
          ]}
        />

        <Show
          when={activeTab() === 'diagnostics'}
          fallback={
            <Card variant="outlined" data-testid="freehand-stream-card">
              <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
                <div class="flex items-center justify-between gap-2">
                  <span class="font-medium text-ink">
                    {props.host.ui.t('label_stream_buffer')}
                  </span>
                  <ProgressPill
                    value={state()?.stream.length ?? 0}
                    max={bufferLimit()}
                    label={props.host.ui.t('value_stream_count', {
                      count: state()?.stream.length ?? 0,
                      limit: bufferLimit(),
                    })}
                    size="xs"
                    data-testid="freehand-stream-pill"
                  />
                </div>
                <Show
                  when={(state()?.stream ?? []).length > 0}
                  fallback={
                    <EmptyStatePanel
                      centered
                      description={props.host.ui.t('empty_stream')}
                    />
                  }
                >
                  <ul class="flex max-h-56 flex-col gap-1 overflow-y-auto rounded-lg border border-edge-muted bg-surface p-2 font-mono text-xs text-ink">
                    <For each={state()?.stream ?? []}>
                      {(event) => (
                        <li class="flex flex-wrap items-baseline gap-1.5">
                          <Badge variant="secondary" size="xs">
                            {event.phase}
                          </Badge>
                          <span class="min-w-0 break-words">
                            {event.summary}
                          </span>
                        </li>
                      )}
                    </For>
                  </ul>
                </Show>
              </Card.Body>
            </Card>
          }
        >
          <Card variant="outlined" data-testid="freehand-diagnostics-card">
            <Card.Body class="flex flex-col gap-2 p-2.5 text-xs">
              <Show
                when={(state()?.diagnostics ?? []).length > 0}
                fallback={
                  <EmptyStatePanel
                    centered
                    description={props.host.ui.t('empty_diagnostics')}
                  />
                }
              >
                <ul class="flex flex-col gap-1.5">
                  <For each={state()?.diagnostics ?? []}>
                    {(check) => (
                      <li class="flex items-center justify-between gap-2">
                        <span class="font-mono text-ink">{check.id}</span>
                        <Badge
                          variant={check.ok ? 'success' : 'outline'}
                          size="xs"
                          class={
                            check.ok
                              ? undefined
                              : 'border-failure/40 bg-failure-bg text-failure-ink'
                          }
                        >
                          {check.ok
                            ? props.host.ui.t('check_ok')
                            : check.detailCode}
                        </Badge>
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
