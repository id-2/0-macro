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
  bootAvdFailClosed,
  dispatchEmulatorActionFailClosed,
  type EmulatorActionKind,
  getAndroidEmuState,
  selectEmulatorSerial,
  setColdBoot,
  setSelectedAvd,
} from './model';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

const AVD_PRESETS: readonly SelectOption<string>[] = [
  { value: 'Pixel_8_API_35', label: 'Pixel 8 (API 35)' },
  { value: 'Medium_Phone_API_34', label: 'Medium Phone (API 34)' },
  { value: 'Tablet_API_35', label: 'Tablet (API 35)' },
];

export function AndroidEmuPanel(props: ComponentProps): JSX.Element {
  const allowColdBoot = useHostSetting<boolean>(
    props.host,
    'allow-cold-boot',
    false
  );
  const maxLogEntries = useHostSetting<number>(
    props.host,
    'max-log-entries',
    50
  );

  onMount(() => {
    if (allowColdBoot.value()) {
      setColdBoot(true);
    }
  });

  const [serialInput, setSerialInput] = createSignal(
    getAndroidEmuState().activeSerial ?? 'emulator-5554'
  );
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);

  const state = () => getAndroidEmuState();

  const handleSelectSerial = () => {
    setErrorKey(undefined);
    const res = selectEmulatorSerial(serialInput(), maxLogEntries.value());
    if (!res.ok) {
      setErrorKey(res.errorKey);
      if (res.errorKey) props.host.ui.toast(res.errorKey);
    } else if (res.value) {
      setSerialInput(res.value);
    }
  };

  const handleBoot = () => {
    setErrorKey(undefined);
    const res = bootAvdFailClosed(
      state().selectedAvd,
      state().coldBoot,
      maxLogEntries.value()
    );
    if (!res.ok) {
      setErrorKey(res.errorKey);
      if (res.errorKey) props.host.ui.toast(res.errorKey);
    }
  };

  const handleAction = (kind: EmulatorActionKind) => {
    setErrorKey(undefined);
    const target = state().activeSerial ?? serialInput();
    const res = dispatchEmulatorActionFailClosed(
      target,
      kind,
      maxLogEntries.value()
    );
    if (!res.ok) {
      setErrorKey(res.errorKey);
      if (res.errorKey) props.host.ui.toast(res.errorKey);
    }
  };

  return (
    <Panel
      class="flex h-full flex-col gap-3 p-3"
      data-testid="android-emu-panel"
      aria-label={props.host.ui.t('panel_android_emulator')}
    >
      <Panel.Header class="flex flex-wrap items-center justify-between gap-2 border-b border-edge-muted pb-2">
        <span class="text-sm font-semibold text-ink">
          {props.host.ui.t('panel_android_emulator')}
        </span>
        <div class="flex items-center gap-1.5">
          <Badge
            size="xs"
            variant="outline"
            class="border-accent/40 bg-accent-bg text-accent"
            data-testid="android-emu-policy-badge"
          >
            {props.host.ui.t('ui_policy_badge')}
          </Badge>
          <Badge
            size="xs"
            variant="outline"
            class="border-warning/40 bg-warning-bg text-warning-ink"
            data-testid="android-emu-runner-badge"
          >
            {props.host.ui.t('ui_runner_unavailable')}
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
                {props.host.ui.t('ui_avd_label')}
              </span>
              <Select<SelectOption<string>>
                options={[...AVD_PRESETS]}
                optionValue="value"
                optionTextValue="label"
                value={AVD_PRESETS.find((p) => p.value === state().selectedAvd)}
                aria-label={props.host.ui.t('ui_avd_label')}
                data-testid="android-emu-avd-select"
                onChange={(opt: SelectOption<string> | null) => {
                  if (opt) setSelectedAvd(opt.value);
                }}
              >
                <Select.Trigger>
                  <Select.Value<SelectOption<string>>>
                    {(sel: {
                      selectedOption: () => SelectOption<string> | undefined;
                    }) => sel.selectedOption()?.label ?? state().selectedAvd}
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
            </div>

            <ToggleSwitch
              size="sm"
              checked={state().coldBoot}
              label={props.host.ui.t('ui_cold_boot_label')}
              data-testid="android-emu-cold-boot-toggle"
              onChange={(checked: boolean) => setColdBoot(checked)}
            />

            <div class="flex flex-wrap items-center gap-2">
              <Button
                size="sm"
                variant="primary"
                data-testid="android-emu-boot-button"
                onClick={handleBoot}
              >
                {props.host.ui.t('ui_boot_avd')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="android-emu-shutdown-button"
                onClick={() => handleAction('shutdown')}
              >
                {props.host.ui.t('ui_shutdown_emulator')}
              </Button>
            </div>
          </div>
        </Card>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-2">
            <label class="flex flex-col gap-1 text-xs font-medium text-ink">
              <span>{props.host.ui.t('ui_serial_label')}</span>
              <Input
                size="sm"
                value={serialInput()}
                placeholder={props.host.ui.t('ui_serial_placeholder')}
                aria-label={props.host.ui.t('ui_serial_label')}
                data-testid="android-emu-serial-input"
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setSerialInput(event.currentTarget.value)}
              />
            </label>
            <div class="flex items-center gap-2">
              <Button
                size="sm"
                variant="outline"
                data-testid="android-emu-select-serial-button"
                onClick={handleSelectSerial}
              >
                {props.host.ui.t('ui_validate_serial')}
              </Button>
              <Show when={state().activeSerial}>
                {(serial) => (
                  <Badge
                    size="xs"
                    variant="success"
                    data-testid="android-emu-active-serial"
                  >
                    {serial()}
                  </Badge>
                )}
              </Show>
            </div>

            <span class="mt-1 text-xs font-medium text-ink">
              {props.host.ui.t('ui_nav_heading')}
            </span>
            <div class="flex flex-wrap items-center gap-2">
              <Button
                size="sm"
                variant="outline"
                data-testid="android-emu-back-button"
                onClick={() => handleAction('back')}
              >
                {props.host.ui.t('ui_nav_back')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="android-emu-home-button"
                onClick={() => handleAction('home')}
              >
                {props.host.ui.t('ui_nav_home')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="android-emu-recent-button"
                onClick={() => handleAction('recent')}
              >
                {props.host.ui.t('ui_nav_recent')}
              </Button>
              <Button
                size="sm"
                variant="outline"
                data-testid="android-emu-screenshot-button"
                onClick={() => handleAction('screenshot')}
              >
                {props.host.ui.t('ui_action_screenshot')}
              </Button>
            </div>
          </div>
        </Card>

        <Show when={errorKey()}>
          {(key) => (
            <Card
              variant="outlined"
              class="border-failure/40 bg-failure-bg p-2.5"
              role="alert"
              data-testid="android-emu-error-banner"
            >
              <span class="text-xs text-failure-ink">
                {props.host.ui.t(key())}
              </span>
            </Card>
          )}
        </Show>

        <Card variant="outlined" class="p-3">
          <div class="flex flex-col gap-1.5">
            <span class="text-xs font-semibold text-ink">
              {props.host.ui.t('ui_adb_log_heading')}
            </span>
            <For
              each={state().adbLog}
              fallback={
                <EmptyStatePanel
                  title={props.host.ui.t('ui_adb_log_empty')}
                  data-testid="android-emu-log-empty"
                />
              }
            >
              {(entry) => (
                <div
                  class="flex items-center justify-between gap-2 rounded border border-edge-muted bg-control px-2 py-1 text-xs"
                  data-testid="android-emu-log-entry"
                >
                  <span class="truncate font-mono text-ink">
                    {entry.commandPreview}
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
