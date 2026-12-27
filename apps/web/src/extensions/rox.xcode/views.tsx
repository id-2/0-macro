import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  ProgressPill,
  Select,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, type JSX, Show } from 'solid-js';
import {
  applyParsedXcresult,
  clearParsedXcresult,
  getXcodeState,
  parseXcresultJson,
  queueBuildFailClosed,
  type XcodeAction,
  type XcodeBuildState,
  type XcodeConfiguration,
} from './model';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

function statusBadgeVariant(
  state: XcodeBuildState
): 'secondary' | 'accent' | 'success' | 'outline' {
  if (state === 'succeeded') return 'success';
  if (state === 'running' || state === 'queued') return 'accent';
  if (state === 'failed' || state === 'unavailable') return 'outline';
  return 'secondary';
}

function statusLabelKey(state: XcodeBuildState): string {
  switch (state) {
    case 'queued':
      return 'ui_status_queued';
    case 'running':
      return 'ui_status_running';
    case 'succeeded':
      return 'ui_status_succeeded';
    case 'failed':
      return 'ui_status_failed';
    case 'unavailable':
      return 'ui_status_unavailable';
    default:
      return 'ui_status_idle';
  }
}

export function XcodeStatusSlot(
  props: SlotProps<'status-bar-item'>
): JSX.Element {
  const state = () => getXcodeState();
  const issueCount = () => {
    const summary = state().latestSummary;
    if (!summary) return 0;
    return summary.errorCount + summary.testFailureCount;
  };
  return (
    <div
      class="flex items-center gap-1.5"
      data-testid="xcode-status-slot"
      aria-label={props.host.ui.t('slot_xcode_status')}
    >
      <Badge
        size="xs"
        variant={statusBadgeVariant(state().latestState)}
        class={
          state().latestState === 'failed'
            ? 'border-failure/40 bg-failure-bg text-failure-ink'
            : state().latestState === 'unavailable'
              ? 'border-warning/40 bg-warning-bg text-warning-ink'
              : undefined
        }
        data-testid="xcode-status-badge"
      >
        {props.host.ui.t(statusLabelKey(state().latestState))}
      </Badge>
      <Show when={issueCount() > 0}>
        <Badge
          size="xs"
          variant="outline"
          class="border-failure/40 bg-failure-bg text-failure-ink"
          data-testid="xcode-status-issues"
        >
          {String(issueCount())}
        </Badge>
      </Show>
    </div>
  );
}

export function XcodePanel(props: ComponentProps): JSX.Element {
  const defaultConfig = useHostSetting<string>(
    props.host,
    'default-configuration',
    'debug'
  );
  const maxDiagnostics = useHostSetting<number>(
    props.host,
    'max-diagnostics',
    50
  );

  const [scheme, setScheme] = createSignal('');
  const [destination, setDestination] = createSignal('');
  const [action, setAction] = createSignal<XcodeAction>('build');
  const [configuration, setConfiguration] = createSignal<XcodeConfiguration>(
    defaultConfig.value() === 'release' ? 'release' : 'debug'
  );
  const [xcresultInput, setXcresultInput] = createSignal('');
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);

  const state = () => getXcodeState();

  const actionOptions = (): SelectOption<XcodeAction>[] => [
    { value: 'build', label: props.host.ui.t('ui_action_build') },
    { value: 'test', label: props.host.ui.t('ui_action_test') },
    { value: 'analyze', label: props.host.ui.t('ui_action_analyze') },
    { value: 'clean', label: props.host.ui.t('ui_action_clean') },
  ];

  const configOptions = (): SelectOption<XcodeConfiguration>[] => [
    { value: 'debug', label: props.host.ui.t('setting_config_debug') },
    { value: 'release', label: props.host.ui.t('setting_config_release') },
  ];

  const handleQueueBuild = () => {
    setErrorKey(undefined);
    const result = queueBuildFailClosed(
      scheme(),
      action(),
      configuration(),
      destination()
    );
    if (!result.ok) {
      setErrorKey(result.errorKey);
      if (result.errorKey) {
        props.host.ui.toast(result.errorKey);
      }
    }
  };

  const handleParseXcresult = () => {
    setErrorKey(undefined);
    const result = parseXcresultJson(xcresultInput(), maxDiagnostics.value());
    if (!result.ok || !result.value) {
      setErrorKey(result.errorKey ?? 'error_invalid_xcresult');
      return;
    }
    applyParsedXcresult(result.value);
  };

  const handleClearDiagnostics = () => {
    setXcresultInput('');
    setErrorKey(undefined);
    clearParsedXcresult();
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="xcode-panel"
      aria-label={props.host.ui.t('panel_xcode')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2 border-b border-edge-muted pb-2">
        <span class="text-sm font-semibold text-ink">
          {props.host.ui.t('panel_xcode')}
        </span>
        <Badge
          size="xs"
          variant="outline"
          class="border-warning/40 bg-warning-bg text-warning-ink"
          data-testid="xcode-runner-badge"
        >
          {props.host.ui.t('ui_runner_unavailable')}
        </Badge>
      </Panel.Header>

      <Panel.Body class="flex flex-col gap-3 overflow-y-auto">
        <Card
          variant="outlined"
          class="border-warning/40 bg-warning-bg p-2.5"
          role="status"
          data-testid="xcode-unavailable-notice"
        >
          <p class="text-xs text-warning-ink">
            {props.host.ui.t('ui_runner_unavailable_detail')}
          </p>
        </Card>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-2">
            <label class="flex flex-col gap-1 text-xs font-medium text-ink">
              <span>{props.host.ui.t('ui_scheme_label')}</span>
              <Input
                size="sm"
                value={scheme()}
                placeholder={props.host.ui.t('ui_scheme_placeholder')}
                aria-label={props.host.ui.t('ui_scheme_label')}
                data-testid="xcode-scheme-input"
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setScheme(event.currentTarget.value)}
              />
            </label>

            <div class="grid grid-cols-2 gap-2">
              <div class="flex flex-col gap-1">
                <span class="text-xs font-medium text-ink">
                  {props.host.ui.t('ui_action_label')}
                </span>
                <Select<SelectOption<XcodeAction>>
                  options={actionOptions()}
                  optionValue="value"
                  optionTextValue="label"
                  value={actionOptions().find((o) => o.value === action())}
                  aria-label={props.host.ui.t('ui_action_label')}
                  data-testid="xcode-action-select"
                  onChange={(opt: SelectOption<XcodeAction> | null) => {
                    if (opt) setAction(opt.value);
                  }}
                >
                  <Select.Trigger>
                    <Select.Value<SelectOption<XcodeAction>>>
                      {(sel: {
                        selectedOption: () =>
                          | SelectOption<XcodeAction>
                          | undefined;
                      }) => sel.selectedOption()?.label ?? action()}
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
                  {props.host.ui.t('ui_configuration_label')}
                </span>
                <Select<SelectOption<XcodeConfiguration>>
                  options={configOptions()}
                  optionValue="value"
                  optionTextValue="label"
                  value={configOptions().find(
                    (o) => o.value === configuration()
                  )}
                  aria-label={props.host.ui.t('ui_configuration_label')}
                  data-testid="xcode-config-select"
                  onChange={(opt: SelectOption<XcodeConfiguration> | null) => {
                    if (opt) setConfiguration(opt.value);
                  }}
                >
                  <Select.Trigger>
                    <Select.Value<SelectOption<XcodeConfiguration>>>
                      {(sel: {
                        selectedOption: () =>
                          | SelectOption<XcodeConfiguration>
                          | undefined;
                      }) => sel.selectedOption()?.label ?? configuration()}
                    </Select.Value>
                    <Select.Icon />
                  </Select.Trigger>
                  <Select.Content portalScope="local">
                    <Select.Listbox />
                  </Select.Content>
                </Select>
              </div>
            </div>

            <label class="flex flex-col gap-1 text-xs font-medium text-ink">
              <span>{props.host.ui.t('ui_destination_label')}</span>
              <Input
                size="sm"
                value={destination()}
                placeholder={props.host.ui.t('ui_destination_placeholder')}
                aria-label={props.host.ui.t('ui_destination_label')}
                data-testid="xcode-destination-input"
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setDestination(event.currentTarget.value)}
              />
            </label>

            <div class="flex items-center gap-2">
              <Button
                size="sm"
                variant="primary"
                data-testid="xcode-queue-button"
                onClick={handleQueueBuild}
              >
                {props.host.ui.t('ui_queue_build')}
              </Button>
              <Badge
                size="xs"
                variant={statusBadgeVariant(state().latestState)}
                data-testid="xcode-build-state"
              >
                {props.host.ui.t(statusLabelKey(state().latestState))}
              </Badge>
            </div>
          </div>
        </Card>

        <Show when={errorKey()}>
          {(key) => (
            <Card
              variant="outlined"
              class="border-failure/40 bg-failure-bg p-2.5"
              role="alert"
              data-testid="xcode-error-banner"
            >
              <span class="text-xs text-failure-ink">
                {props.host.ui.t(key())}
              </span>
            </Card>
          )}
        </Show>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-2">
            <span class="text-xs font-semibold text-ink">
              {props.host.ui.t('ui_xcresult_heading')}
            </span>
            <Input
              size="sm"
              value={xcresultInput()}
              placeholder={props.host.ui.t('ui_xcresult_placeholder')}
              aria-label={props.host.ui.t('ui_xcresult_heading')}
              data-testid="xcode-xcresult-input"
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setXcresultInput(event.currentTarget.value)}
            />
            <div class="flex items-center gap-2">
              <Button
                size="sm"
                variant="outline"
                data-testid="xcode-parse-button"
                onClick={handleParseXcresult}
              >
                {props.host.ui.t('ui_parse_xcresult')}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                data-testid="xcode-clear-button"
                onClick={handleClearDiagnostics}
              >
                {props.host.ui.t('ui_clear_diagnostics')}
              </Button>
            </div>

            <Show
              when={state().latestSummary}
              fallback={
                <EmptyStatePanel
                  title={props.host.ui.t('ui_no_diagnostics')}
                  data-testid="xcode-no-diagnostics"
                />
              }
            >
              {(summary) => (
                <div
                  class="flex flex-col gap-2"
                  data-testid="xcode-diagnostics-summary"
                >
                  <div class="flex flex-wrap items-center gap-2">
                    <Badge
                      size="xs"
                      variant="outline"
                      class="border-failure/40 bg-failure-bg text-failure-ink"
                    >
                      {`${props.host.ui.t('ui_errors_count')}: ${summary().errorCount}`}
                    </Badge>
                    <Badge
                      size="xs"
                      variant="outline"
                      class="border-warning/40 bg-warning-bg text-warning-ink"
                    >
                      {`${props.host.ui.t('ui_warnings_count')}: ${summary().warningCount}`}
                    </Badge>
                    <Badge
                      size="xs"
                      variant="outline"
                      class="border-accent/40 bg-accent-bg text-accent"
                    >
                      {`${props.host.ui.t('ui_test_failures_count')}: ${summary().testFailureCount}`}
                    </Badge>
                    <ProgressPill
                      value={summary().errorCount + summary().testFailureCount}
                      max={Math.max(
                        1,
                        summary().errorCount +
                          summary().warningCount +
                          summary().testFailureCount
                      )}
                      label={summary().status}
                    />
                  </div>

                  <Show when={summary().diagnostics.length > 0}>
                    <div class="flex flex-col gap-1">
                      <span class="text-xs font-medium text-ink-muted">
                        {props.host.ui.t('ui_diagnostics_heading')}
                      </span>
                      <For each={summary().diagnostics}>
                        {(diag) => (
                          <div class="rounded border border-edge-muted bg-control px-2 py-1 text-xs">
                            <span
                              class={
                                diag.severity === 'error'
                                  ? 'font-medium text-failure-ink'
                                  : 'font-medium text-warning-ink'
                              }
                            >
                              {diag.severity.toUpperCase()}
                            </span>
                            <span class="ml-1.5 text-ink">{diag.message}</span>
                            <Show when={diag.file}>
                              {(file) => (
                                <span class="ml-1.5 text-ink-muted">
                                  {diag.line
                                    ? `${file()}:${diag.line}`
                                    : file()}
                                </span>
                              )}
                            </Show>
                          </div>
                        )}
                      </For>
                    </div>
                  </Show>

                  <Show when={summary().testFailures.length > 0}>
                    <div class="flex flex-col gap-1">
                      <span class="text-xs font-medium text-ink-muted">
                        {props.host.ui.t('ui_test_failures_heading')}
                      </span>
                      <For each={summary().testFailures}>
                        {(failure) => (
                          <div class="rounded border border-failure/40 bg-failure-bg px-2 py-1 text-xs">
                            <span class="font-medium text-failure-ink">
                              {failure.testName}
                            </span>
                            <span class="ml-1.5 text-ink">
                              {failure.message}
                            </span>
                          </div>
                        )}
                      </For>
                    </div>
                  </Show>
                </div>
              )}
            </Show>
          </div>
        </Card>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-1.5">
            <span class="text-xs font-semibold text-ink">
              {props.host.ui.t('ui_build_history_heading')}
            </span>
            <For
              each={state().runs}
              fallback={
                <span class="text-xs text-ink-muted">
                  {props.host.ui.t('ui_no_runs')}
                </span>
              }
            >
              {(run) => (
                <div class="flex items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2 py-1 text-xs">
                  <span class="truncate text-ink">
                    {`${run.scheme} (${run.action}, ${run.configuration})`}
                  </span>
                  <Badge size="xs" variant={statusBadgeVariant(run.state)}>
                    {props.host.ui.t(statusLabelKey(run.state))}
                  </Badge>
                </div>
              )}
            </For>
          </div>
        </Card>
      </Panel.Body>
    </Panel>
  );
}
