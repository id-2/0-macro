import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, type JSX, onMount, Show } from 'solid-js';
import {
  attachSimulatorUdid,
  dispatchSimulatorActionFailClosed,
  getIosSimState,
  type SimulatorActionKind,
  type SimulatorAppearance,
  type SimulatorOrientation,
  setHumanTakeover,
  setSimAppearance,
  setSimOrientation,
} from './model';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

const KNOWN_SIM_PRESETS: readonly SelectOption<string>[] = [
  {
    value: '11111111-2222-4333-8444-555555555555',
    label: 'iPhone 16 (template UDID)',
  },
  {
    value: 'AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE',
    label: 'iPad Pro 13 (template UDID)',
  },
];

export function IosSimPanel(props: ComponentProps): JSX.Element {
  const defaultAppearance = useHostSetting<string>(
    props.host,
    'default-appearance',
    'light'
  );
  const takeoverDefault = useHostSetting<boolean>(
    props.host,
    'human-takeover-default',
    false
  );

  onMount(() => {
    if (defaultAppearance.value() === 'dark') {
      setSimAppearance('dark');
    }
    if (takeoverDefault.value()) {
      setHumanTakeover(true);
    }
  });

  const [udidInput, setUdidInput] = createSignal(
    getIosSimState().attachedUdid ?? ''
  );
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);

  const state = () => getIosSimState();

  const appearanceOptions = (): SelectOption<SimulatorAppearance>[] => [
    { value: 'light', label: props.host.ui.t('setting_appearance_light') },
    { value: 'dark', label: props.host.ui.t('setting_appearance_dark') },
  ];

  const orientationOptions = (): SelectOption<SimulatorOrientation>[] => [
    {
      value: 'portrait',
      label: props.host.ui.t('ui_orientation_portrait'),
    },
    {
      value: 'landscape-left',
      label: props.host.ui.t('ui_orientation_landscape_left'),
    },
    {
      value: 'landscape-right',
      label: props.host.ui.t('ui_orientation_landscape_right'),
    },
    {
      value: 'upside-down',
      label: props.host.ui.t('ui_orientation_upside_down'),
    },
  ];

  const handleAttach = () => {
    setErrorKey(undefined);
    const result = attachSimulatorUdid(udidInput());
    if (!result.ok) {
      setErrorKey(result.errorKey);
    } else if (result.value) {
      setUdidInput(result.value);
    }
  };

  const handleAction = (kind: SimulatorActionKind) => {
    setErrorKey(undefined);
    const target = state().attachedUdid ?? udidInput();
    const res = dispatchSimulatorActionFailClosed(target, 'human', kind);
    if (!res.ok) {
      setErrorKey(res.errorKey);
      if (res.errorKey) {
        props.host.ui.toast(res.errorKey);
      }
    }
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="ios-sim-panel"
      aria-label={props.host.ui.t('panel_ios_simulator')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2 border-b border-edge-muted pb-2">
        <span class="text-sm font-semibold text-ink">
          {props.host.ui.t('panel_ios_simulator')}
        </span>
        <div class="flex items-center gap-1.5">
          <Badge
            size="xs"
            variant="outline"
            class="border-warning/40 bg-warning-bg text-warning-ink"
            data-testid="ios-sim-runner-badge"
          >
            {props.host.ui.t('ui_runner_unavailable')}
          </Badge>
          <Badge
            size="xs"
            variant={state().humanTakeover ? 'outline' : 'secondary'}
            class={
              state().humanTakeover
                ? 'border-failure/40 bg-failure-bg text-failure-ink'
                : undefined
            }
            data-testid="ios-sim-lock-badge"
          >
            {state().humanTakeover
              ? props.host.ui.t('ui_takeover_active')
              : props.host.ui.t('ui_agent_allowed')}
          </Badge>
        </div>
      </Panel.Header>

      <Panel.Body class="flex flex-col gap-3 overflow-y-auto">
        <Card
          variant="outlined"
          class="border-warning/40 bg-warning-bg p-2.5"
          role="status"
        >
          <p class="text-xs text-warning-ink">
            {props.host.ui.t('ui_runner_unavailable_detail')}
          </p>
        </Card>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-2">
            <div class="flex flex-col gap-1">
              <span class="text-xs font-medium text-ink">
                {props.host.ui.t('ui_device_picker_label')}
              </span>
              <Select<SelectOption<string>>
                options={[...KNOWN_SIM_PRESETS]}
                optionValue="value"
                optionTextValue="label"
                value={KNOWN_SIM_PRESETS.find((p) => p.value === udidInput())}
                aria-label={props.host.ui.t('ui_device_picker_label')}
                data-testid="ios-sim-device-select"
                onChange={(opt: SelectOption<string> | null) => {
                  if (opt) setUdidInput(opt.value);
                }}
              >
                <Select.Trigger>
                  <Select.Value<SelectOption<string>>>
                    {(sel: {
                      selectedOption: () => SelectOption<string> | undefined;
                    }) =>
                      sel.selectedOption()?.label ??
                      props.host.ui.t('ui_detached_badge')
                    }
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>

            <label class="flex flex-col gap-1 text-xs font-medium text-ink">
              <span>{props.host.ui.t('ui_udid_label')}</span>
              <Input
                size="sm"
                value={udidInput()}
                placeholder={props.host.ui.t('ui_udid_placeholder')}
                aria-label={props.host.ui.t('ui_udid_label')}
                data-testid="ios-sim-udid-input"
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setUdidInput(event.currentTarget.value)}
              />
            </label>

            <div class="flex items-center gap-2">
              <Button
                size="sm"
                variant="primary"
                data-testid="ios-sim-attach-button"
                onClick={handleAttach}
              >
                {props.host.ui.t('ui_validate_udid')}
              </Button>
              <Badge
                size="xs"
                variant={state().attachedUdid ? 'success' : 'secondary'}
                data-testid="ios-sim-attached-badge"
              >
                {state().attachedUdid ?? props.host.ui.t('ui_detached_badge')}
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
              data-testid="ios-sim-error-banner"
            >
              <span class="text-xs text-failure-ink">
                {props.host.ui.t(key())}
              </span>
            </Card>
          )}
        </Show>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-2.5">
            <div class="grid grid-cols-2 gap-2">
              <div class="flex flex-col gap-1">
                <span class="text-xs font-medium text-ink">
                  {props.host.ui.t('ui_appearance_label')}
                </span>
                <Select<SelectOption<SimulatorAppearance>>
                  options={appearanceOptions()}
                  optionValue="value"
                  optionTextValue="label"
                  value={appearanceOptions().find(
                    (o) => o.value === state().appearance
                  )}
                  aria-label={props.host.ui.t('ui_appearance_label')}
                  data-testid="ios-sim-appearance-select"
                  onChange={(opt: SelectOption<SimulatorAppearance> | null) => {
                    if (opt) setSimAppearance(opt.value);
                  }}
                >
                  <Select.Trigger>
                    <Select.Value<SelectOption<SimulatorAppearance>>>
                      {(sel: {
                        selectedOption: () =>
                          | SelectOption<SimulatorAppearance>
                          | undefined;
                      }) => sel.selectedOption()?.label ?? state().appearance}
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
                  {props.host.ui.t('ui_rotation_label')}
                </span>
                <Select<SelectOption<SimulatorOrientation>>
                  options={orientationOptions()}
                  optionValue="value"
                  optionTextValue="label"
                  value={orientationOptions().find(
                    (o) => o.value === state().orientation
                  )}
                  aria-label={props.host.ui.t('ui_rotation_label')}
                  data-testid="ios-sim-orientation-select"
                  onChange={(
                    opt: SelectOption<SimulatorOrientation> | null
                  ) => {
                    if (opt) setSimOrientation(opt.value);
                  }}
                >
                  <Select.Trigger>
                    <Select.Value<SelectOption<SimulatorOrientation>>>
                      {(sel: {
                        selectedOption: () =>
                          | SelectOption<SimulatorOrientation>
                          | undefined;
                      }) => sel.selectedOption()?.label ?? state().orientation}
                    </Select.Value>
                    <Select.Icon />
                  </Select.Trigger>
                  <Select.Content portalScope="local">
                    <Select.Listbox />
                  </Select.Content>
                </Select>
              </div>
            </div>

            <ToggleSwitch
              size="sm"
              checked={state().humanTakeover}
              label={props.host.ui.t('ui_takeover_label')}
              data-testid="ios-sim-takeover-toggle"
              onChange={(checked: boolean) => setHumanTakeover(checked)}
            />

            <div class="flex flex-wrap items-center gap-2">
              <Button
                size="sm"
                variant="outline"
                data-testid="ios-sim-tap-button"
                onClick={() => handleAction('tap')}
              >
                {props.host.ui.t('ui_action_tap')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="ios-sim-home-button"
                onClick={() => handleAction('home')}
              >
                {props.host.ui.t('ui_action_home')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="ios-sim-screenshot-button"
                onClick={() => handleAction('screenshot')}
              >
                {props.host.ui.t('ui_action_screenshot')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="ios-sim-appearance-button"
                onClick={() => handleAction('appearance')}
              >
                {props.host.ui.t('ui_action_appearance')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="ios-sim-rotate-button"
                onClick={() => handleAction('rotate')}
              >
                {props.host.ui.t('ui_action_rotate')}
              </Button>
            </div>
          </div>
        </Card>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-1.5">
            <span class="text-xs font-semibold text-ink">
              {props.host.ui.t('ui_audit_log_heading')}
            </span>
            <For
              each={state().auditLog}
              fallback={
                <EmptyStatePanel
                  title={props.host.ui.t('ui_audit_log_empty')}
                  data-testid="ios-sim-audit-empty"
                />
              }
            >
              {(entry) => (
                <div
                  class="flex items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2 py-1 text-xs"
                  data-testid="ios-sim-audit-entry"
                >
                  <span class="truncate text-ink">
                    {`#${entry.sequence} ${entry.actor} ${entry.kind} (${entry.udid.slice(0, 8)})`}
                  </span>
                  <Badge
                    size="xs"
                    variant="outline"
                    class={
                      entry.outcome === 'refused'
                        ? 'border-failure/40 bg-failure-bg text-failure-ink'
                        : 'border-warning/40 bg-warning-bg text-warning-ink'
                    }
                  >
                    {entry.outcome}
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
