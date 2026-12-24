// SolidJS slot and settings views for `rox.agent-icons`.
import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Card,
  Select,
  ToggleSwitch,
  useHostSetting,
} from '@rox-one/extension-sdk/ui';
import { For, Match, Show, Switch } from 'solid-js';
import {
  badgeVariantForStyle,
  type IconBadgeStyle,
  type IconGlyphSize,
  PROVIDER_BADGE_SPECS,
  readIconSettings,
  resolveProviderSpec,
  svgSizeClass,
} from './model';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

function GeometricGlyph(props: { providerId: string; sizeClass: string }) {
  return (
    <Switch
      fallback={
        <svg
          aria-hidden="true"
          viewBox="0 0 16 16"
          class={props.sizeClass}
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <circle cx="8" cy="8" r="5" />
          <circle cx="8" cy="8" r="1.5" fill="currentColor" stroke="none" />
        </svg>
      }
    >
      <Match when={props.providerId === 'acp-custom'}>
        <svg
          aria-hidden="true"
          viewBox="0 0 16 16"
          class={props.sizeClass}
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <polygon points="8,2 14,5.5 14,10.5 8,14 2,10.5 2,5.5" />
          <circle cx="8" cy="8" r="1.6" fill="currentColor" stroke="none" />
        </svg>
      </Match>
      <Match when={props.providerId === 'claude-custom'}>
        <svg
          aria-hidden="true"
          viewBox="0 0 16 16"
          class={props.sizeClass}
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <path d="M8 2L13.5 8L8 14L2.5 8Z" />
          <path d="M8 5V11M5 8H11" />
        </svg>
      </Match>
      <Match when={props.providerId === 'codex-custom'}>
        <svg
          aria-hidden="true"
          viewBox="0 0 16 16"
          class={props.sizeClass}
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <rect x="2.5" y="2.5" width="11" height="11" rx="2.5" />
          <path d="M6 6L4.5 8L6 10M10 6L11.5 8L10 10" />
        </svg>
      </Match>
      <Match when={props.providerId === 'gemini-custom'}>
        <svg
          aria-hidden="true"
          viewBox="0 0 16 16"
          class={props.sizeClass}
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <path d="M8 2C8 5.5 10.5 8 14 8C10.5 8 8 10.5 8 14C8 10.5 5.5 8 2 8C5.5 8 8 5.5 8 2Z" />
        </svg>
      </Match>
    </Switch>
  );
}

export function ProviderIconSlot(props: SlotProps<'provider-icon'>) {
  const settings = () => readIconSettings(props.host);
  const spec = () => resolveProviderSpec(props.props.provider);

  return (
    <Badge
      variant={badgeVariantForStyle(settings().badgeStyle)}
      size="xs"
      data-testid={`agent-icon-${props.props.provider}`}
      data-provider={props.props.provider}
      data-badge-style={settings().badgeStyle}
      aria-label={props.host.ui.t(spec().labelKey)}
      class={props.props.class}
    >
      <GeometricGlyph
        providerId={spec().id}
        sizeClass={svgSizeClass(settings().iconSize)}
      />
      <Show when={settings().showLabel}>
        <span>{spec().shortCode}</span>
      </Show>
    </Badge>
  );
}

export function SettingsPage(props: ComponentProps) {
  const badgeStyle = useHostSetting<string>(
    props.host,
    'badge-style',
    'outlined'
  );
  const showLabel = useHostSetting<boolean>(props.host, 'show-label', true);
  const iconSize = useHostSetting<string>(props.host, 'icon-size', 'md');

  const styleOptions = (): SelectOption<IconBadgeStyle>[] => [
    {
      value: 'outlined',
      label: props.host.ui.t('setting_badge-style_outlined'),
    },
    { value: 'filled', label: props.host.ui.t('setting_badge-style_filled') },
    {
      value: 'minimal',
      label: props.host.ui.t('setting_badge-style_minimal'),
    },
  ];

  const sizeOptions = (): SelectOption<IconGlyphSize>[] => [
    { value: 'sm', label: props.host.ui.t('setting_icon-size_sm') },
    { value: 'md', label: props.host.ui.t('setting_icon-size_md') },
    { value: 'lg', label: props.host.ui.t('setting_icon-size_lg') },
  ];

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-testid="agent-icons-settings"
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
              {props.host.ui.t('setting_badge-style_label')}
            </span>
            <Select<SelectOption<IconBadgeStyle>>
              options={styleOptions()}
              optionValue="value"
              optionTextValue="label"
              value={styleOptions().find((o) => o.value === badgeStyle.value())}
              onChange={(opt: SelectOption<IconBadgeStyle> | null) => {
                if (opt) void badgeStyle.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_badge-style_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<IconBadgeStyle>>>
                  {(state: {
                    selectedOption: () =>
                      | SelectOption<IconBadgeStyle>
                      | undefined;
                  }) => state.selectedOption()?.label ?? badgeStyle.value()}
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
              {props.host.ui.t('setting_icon-size_label')}
            </span>
            <Select<SelectOption<IconGlyphSize>>
              options={sizeOptions()}
              optionValue="value"
              optionTextValue="label"
              value={sizeOptions().find((o) => o.value === iconSize.value())}
              onChange={(opt: SelectOption<IconGlyphSize> | null) => {
                if (opt) void iconSize.set(opt.value);
              }}
              aria-label={props.host.ui.t('setting_icon-size_label')}
            >
              <Select.Trigger>
                <Select.Value<SelectOption<IconGlyphSize>>>
                  {(state: {
                    selectedOption: () =>
                      | SelectOption<IconGlyphSize>
                      | undefined;
                  }) => state.selectedOption()?.label ?? iconSize.value()}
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
            checked={showLabel.value()}
            label={props.host.ui.t('setting_show-label_label')}
            onChange={(checked: boolean) => {
              void showLabel.set(checked);
            }}
          />

          <div class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-ink-muted">
              {props.host.ui.t('ui_preview_heading')}
            </span>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <For each={PROVIDER_BADGE_SPECS}>
                {(spec) => (
                  <div class="flex items-center justify-between gap-2 rounded-lg border border-edge-muted bg-surface px-2.5 py-2">
                    <span class="text-xs text-ink">
                      {props.host.ui.t(spec.labelKey)}
                    </span>
                    <ProviderIconSlot
                      host={props.host}
                      slot="provider-icon"
                      props={{ provider: spec.id }}
                    />
                  </div>
                )}
              </For>
            </div>
          </div>
        </Card.Body>
      </Card>
    </section>
  );
}
