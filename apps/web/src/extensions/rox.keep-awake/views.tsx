import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Select,
  Slider,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { type JSX, onMount, Show } from 'solid-js';
import {
  type DurationPresetValue,
  formatRemainingSeconds,
  getWakeLockManager,
  MAX_DURATION_MINUTES,
  MIN_DURATION_MINUTES,
} from './model';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

export function KeepAwakeStatusSlot(
  props: SlotProps<'status-bar-item'>
): JSX.Element {
  const manager = getWakeLockManager();
  const state = () => manager.readState();

  const statusLabel = () => {
    const s = state();
    if (s.status === 'unsupported') {
      return props.host.ui.t('ui_status_unsupported');
    }
    if (s.status === 'active') {
      if (s.indefinite) {
        return props.host.ui.t('ui_status_indefinite');
      }
      return `${props.host.ui.t('ui_status_active')} ${formatRemainingSeconds(s.remainingSeconds)}`;
    }
    return props.host.ui.t('ui_status_off');
  };

  const handleToggle = async () => {
    const res = await manager.toggle();
    props.host.ui.toast(res.toastKey);
  };

  return (
    <div
      class="flex items-center gap-1.5"
      data-testid="keep-awake-status-slot"
      aria-label={props.host.ui.t('slot_keep_awake_status')}
    >
      <Button
        size="sm"
        variant="ghost"
        disabled={state().status === 'unsupported'}
        data-testid="keep-awake-status-toggle"
        onClick={() => void handleToggle()}
      >
        <Badge
          size="xs"
          variant={
            state().status === 'active'
              ? 'success'
              : state().status === 'unsupported'
                ? 'outline'
                : 'secondary'
          }
          class={
            state().status === 'unsupported'
              ? 'border-warning/40 bg-warning-bg text-warning-ink'
              : undefined
          }
          data-testid="keep-awake-status-badge"
        >
          {statusLabel()}
        </Badge>
      </Button>
    </div>
  );
}

export function KeepAwakeSettingsPage(props: ComponentProps): JSX.Element {
  const manager = getWakeLockManager();
  const defaultDuration = useHostSetting<number>(
    props.host,
    'default-duration-minutes',
    60
  );
  const defaultIndefinite = useHostSetting<boolean>(
    props.host,
    'default-indefinite',
    false
  );

  onMount(() => {
    if (manager.readState().status !== 'active') {
      if (props.host.settings.get('default-duration-minutes') !== undefined) {
        manager.setDurationMinutes(defaultDuration.value());
      }
      if (props.host.settings.get('default-indefinite') !== undefined) {
        manager.setIndefinite(defaultIndefinite.value());
      }
    }
  });

  const state = () => manager.readState();

  const presetOptions = (): SelectOption<DurationPresetValue>[] => [
    { value: '15', label: props.host.ui.t('ui_preset_15') },
    { value: '30', label: props.host.ui.t('ui_preset_30') },
    { value: '60', label: props.host.ui.t('ui_preset_60') },
    { value: '120', label: props.host.ui.t('ui_preset_120') },
    { value: '240', label: props.host.ui.t('ui_preset_240') },
    { value: '480', label: props.host.ui.t('ui_preset_480') },
    { value: 'indefinite', label: props.host.ui.t('ui_preset_indefinite') },
  ];

  const selectedPreset = (): DurationPresetValue => {
    const s = state();
    if (s.indefinite) return 'indefinite';
    const asStr = String(s.durationMinutes);
    if (
      asStr === '15' ||
      asStr === '30' ||
      asStr === '60' ||
      asStr === '120' ||
      asStr === '240' ||
      asStr === '480'
    ) {
      return asStr;
    }
    return '60';
  };

  const handleToggle = async () => {
    const res = await manager.toggle();
    props.host.ui.toast(res.toastKey);
  };

  return (
    <Card
      variant="outlined"
      class="flex flex-col gap-3 p-4"
      data-testid="keep-awake-settings"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-edge-muted pb-2">
        <span class="text-sm font-semibold text-ink">
          {props.host.ui.t('panel_settings')}
        </span>
        <Badge
          size="xs"
          variant={
            state().status === 'active'
              ? 'success'
              : state().status === 'unsupported'
                ? 'outline'
                : 'secondary'
          }
          class={
            state().status === 'unsupported'
              ? 'border-warning/40 bg-warning-bg text-warning-ink'
              : undefined
          }
          data-testid="keep-awake-settings-badge"
        >
          {state().status === 'active'
            ? props.host.ui.t('ui_status_active')
            : state().status === 'unsupported'
              ? props.host.ui.t('ui_status_unsupported')
              : props.host.ui.t('ui_status_off')}
        </Badge>
      </div>

      <Show when={state().status === 'unsupported'}>
        <Card
          variant="outlined"
          class="border-warning/40 bg-warning-bg p-2.5"
          role="status"
          data-testid="keep-awake-unsupported-notice"
        >
          <div class="flex flex-col gap-0.5">
            <span class="text-xs font-semibold text-warning-ink">
              {props.host.ui.t('ui_unsupported_title')}
            </span>
            <span class="text-xs text-warning-ink">
              {props.host.ui.t('ui_unsupported_detail')}
            </span>
          </div>
        </Card>
      </Show>

      <div class="flex flex-col gap-1">
        <span class="text-xs font-medium text-ink">
          {props.host.ui.t('ui_duration_preset_label')}
        </span>
        <Select<SelectOption<DurationPresetValue>>
          options={presetOptions()}
          optionValue="value"
          optionTextValue="label"
          value={presetOptions().find((o) => o.value === selectedPreset())}
          aria-label={props.host.ui.t('ui_duration_preset_label')}
          data-testid="keep-awake-preset-select"
          onChange={(opt: SelectOption<DurationPresetValue> | null) => {
            if (opt) manager.applyPreset(opt.value);
          }}
        >
          <Select.Trigger>
            <Select.Value<SelectOption<DurationPresetValue>>>
              {(sel: {
                selectedOption: () =>
                  | SelectOption<DurationPresetValue>
                  | undefined;
              }) => sel.selectedOption()?.label ?? selectedPreset()}
            </Select.Value>
            <Select.Icon />
          </Select.Trigger>
          <Select.Content portalScope="local">
            <Select.Listbox />
          </Select.Content>
        </Select>
      </div>

      <Slider
        minValue={MIN_DURATION_MINUTES}
        maxValue={MAX_DURATION_MINUTES}
        step={15}
        value={[state().durationMinutes]}
        disabled={state().indefinite}
        aria-label={props.host.ui.t('ui_duration_slider_label')}
        data-testid="keep-awake-duration-slider"
        onChange={(values: number[]) => {
          const next = values[0];
          if (typeof next === 'number') {
            manager.setDurationMinutes(next);
          }
        }}
      >
        <div class="flex items-center justify-between text-xs text-ink">
          <Slider.Label>
            {props.host.ui.t('ui_duration_slider_label')}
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

      <ToggleSwitch
        size="sm"
        checked={state().indefinite}
        label={props.host.ui.t('ui_indefinite_label')}
        data-testid="keep-awake-indefinite-toggle"
        onChange={(checked: boolean) => manager.setIndefinite(checked)}
      />

      <Show when={state().status === 'active' && !state().indefinite}>
        <div
          class="flex items-center justify-between rounded border border-edge-muted bg-control px-3 py-2 text-xs"
          data-testid="keep-awake-countdown"
        >
          <span class="text-ink-muted">
            {props.host.ui.t('ui_countdown_label')}
          </span>
          <span class="font-mono font-semibold text-ink tabular-nums">
            {formatRemainingSeconds(state().remainingSeconds)}
          </span>
        </div>
      </Show>

      <div class="flex items-center gap-2">
        <Button
          size="sm"
          variant={state().status === 'active' ? 'outline' : 'primary'}
          disabled={state().status === 'unsupported'}
          data-testid="keep-awake-toggle-button"
          onClick={() => void handleToggle()}
        >
          {state().status === 'active'
            ? props.host.ui.t('ui_release_lock')
            : props.host.ui.t('ui_enable_lock')}
        </Button>
      </div>
    </Card>
  );
}
