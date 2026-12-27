// SolidJS settings and live typography preview for `rox.fonts`.
import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Card,
  Select,
  Slider,
  Surface,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { For } from 'solid-js';
import {
  buildTypographyTokens,
  DEFAULT_FONTS_SETTINGS,
  type FontFamilyKey,
  type MonoFamilyKey,
  normalizeFontsSettings,
} from './model';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

export function SettingsPage(props: ComponentProps) {
  const fontFamily = useHostSetting<string>(
    props.host,
    'font-family',
    DEFAULT_FONTS_SETTINGS.fontFamily
  );
  const monoFamily = useHostSetting<string>(
    props.host,
    'mono-family',
    DEFAULT_FONTS_SETTINGS.monoFamily
  );
  const fontSizePx = useHostSetting<number>(
    props.host,
    'font-size-px',
    DEFAULT_FONTS_SETTINGS.fontSizePx
  );
  const lineHeight = useHostSetting<number>(
    props.host,
    'line-height',
    DEFAULT_FONTS_SETTINGS.lineHeight
  );

  const familyOptions = (): SelectOption<FontFamilyKey>[] => [
    {
      value: 'system',
      label: props.host.ui.t('setting_font-family_system'),
    },
    { value: 'inter', label: props.host.ui.t('setting_font-family_inter') },
    { value: 'serif', label: props.host.ui.t('setting_font-family_serif') },
    {
      value: 'rounded',
      label: props.host.ui.t('setting_font-family_rounded'),
    },
  ];

  const monoOptions = (): SelectOption<MonoFamilyKey>[] => [
    {
      value: 'roboto-mono',
      label: props.host.ui.t('setting_mono-family_roboto'),
    },
    {
      value: 'jetbrains-mono',
      label: props.host.ui.t('setting_mono-family_jetbrains'),
    },
    {
      value: 'ibm-plex-mono',
      label: props.host.ui.t('setting_mono-family_ibm'),
    },
    {
      value: 'system-mono',
      label: props.host.ui.t('setting_mono-family_system'),
    },
  ];

  const currentSettings = () =>
    normalizeFontsSettings({
      'font-family': fontFamily.value(),
      'mono-family': monoFamily.value(),
      'font-size-px': fontSizePx.value(),
      'line-height': lineHeight.value(),
    });

  const tokens = () => buildTypographyTokens(currentSettings());
  const tokenEntries = () =>
    Object.entries(tokens()).filter(
      (entry): entry is [string, string] => typeof entry[1] === 'string'
    );

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="fonts-settings"
    >
      <Card variant="outlined">
        <Card.Header>
          <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>
        <Card.Body class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_font-family_label')}
            </span>
            <Select<SelectOption<FontFamilyKey>>
              options={familyOptions()}
              optionValue="value"
              optionTextValue="label"
              value={familyOptions().find(
                (o) => o.value === fontFamily.value()
              )}
              onChange={(opt: SelectOption<FontFamilyKey> | null) => {
                if (opt) void fontFamily.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_font-family_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<FontFamilyKey>>>
                  {(state: {
                    selectedOption: () =>
                      | SelectOption<FontFamilyKey>
                      | undefined;
                  }) => state.selectedOption()?.label ?? fontFamily.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('setting_mono-family_label')}
            </span>
            <Select<SelectOption<MonoFamilyKey>>
              options={monoOptions()}
              optionValue="value"
              optionTextValue="label"
              value={monoOptions().find((o) => o.value === monoFamily.value())}
              onChange={(opt: SelectOption<MonoFamilyKey> | null) => {
                if (opt) void monoFamily.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_mono-family_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<MonoFamilyKey>>>
                  {(state: {
                    selectedOption: () =>
                      | SelectOption<MonoFamilyKey>
                      | undefined;
                  }) => state.selectedOption()?.label ?? monoFamily.value()}
                </Select.Value>
                <Select.Icon />
              </Select.Trigger>
              <Select.Content portalScope="local">
                <Select.Listbox />
              </Select.Content>
            </Select>
          </div>

          <Slider
            minValue={12}
            maxValue={20}
            step={1}
            value={[currentSettings().fontSizePx]}
            aria-label={props.host.ui.t('setting_font-size-px_label')}
            onChange={(values: number[]) => {
              const next = values[0];
              if (next !== undefined) void fontSizePx.set(next);
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('setting_font-size-px_label')}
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

          <Slider
            minValue={1.2}
            maxValue={2.0}
            step={0.05}
            value={[currentSettings().lineHeight]}
            aria-label={props.host.ui.t('setting_line-height_label')}
            onChange={(values: number[]) => {
              const next = values[0];
              if (next !== undefined) void lineHeight.set(next);
            }}
          >
            <div class="flex items-center justify-between text-xs text-ink-muted">
              <Slider.Label>
                {props.host.ui.t('setting_line-height_label')}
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

          <Surface
            class="flex flex-col gap-2 rounded-xl border border-edge-muted bg-surface p-3"
            data-testid="fonts-preview-box"
            style={{
              'font-family': tokens()['--rox-chat-font-family'],
              'font-size': tokens()['--rox-chat-font-size'],
              'line-height': tokens()['--rox-chat-line-height'],
            }}
          >
            <p class="text-ink">{props.host.ui.t('ui_preview_prose')}</p>
            <code
              class="rounded-md border border-edge-muted bg-surface-1 px-2 py-1 text-ink"
              style={{
                'font-family': tokens()['--rox-chat-mono-family'],
              }}
            >
              {props.host.ui.t('ui_preview_code')}
            </code>
          </Surface>

          <div class="flex flex-col gap-1">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('ui_tokens_heading')}
            </span>
            <For each={tokenEntries()}>
              {([name, value]) => (
                <div class="flex items-center justify-between gap-2 border-b border-edge-muted py-1 text-xs">
                  <code class="text-ink">{name}</code>
                  <code class="truncate text-ink-muted">{value}</code>
                </div>
              )}
            </For>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}
