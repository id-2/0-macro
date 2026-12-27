// SolidJS views for `rox.chat-styling` (B20).
import type { ComponentProps, SettingValue } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Surface,
  Tabs,
  ToggleSwitch,
  toast,
} from '@rox-one/extension-sdk/ui';
import { createSignal, For, onCleanup, Show } from 'solid-js';
import {
  buildSlotMap,
  buildStyleSlotTokens,
  type ComposerStyle,
  DEFAULT_CHAT_STYLING_SETTINGS,
  readChatStylingSettings,
  type ToolRowStyle,
  type WorkIndicatorStyle,
} from './styling';

function useReactiveSettings(host: ComponentProps['host']) {
  const [version, setVersion] = createSignal(0);
  const [saveError, setSaveError] = createSignal<string | undefined>(undefined);
  const [saving, setSaving] = createSignal(false);

  const off = host.settings.onChange(() => {
    setVersion((v) => v + 1);
  });
  onCleanup(off);

  const settings = () => {
    version();
    return readChatStylingSettings(host);
  };

  async function update(key: string, value: SettingValue): Promise<void> {
    setSaveError(undefined);
    setSaving(true);
    try {
      await host.settings.set(key, value);
      setVersion((v) => v + 1);
    } catch {
      const msg = host.ui.t('error_settings_save_failed');
      setSaveError(msg);
      toast.failure(msg);
    } finally {
      setSaving(false);
    }
  }

  async function resetDefaults(): Promise<void> {
    setSaveError(undefined);
    setSaving(true);
    try {
      for (const [key, value] of Object.entries(
        DEFAULT_CHAT_STYLING_SETTINGS
      )) {
        await host.settings.set(key, value);
      }
      setVersion((v) => v + 1);
    } catch {
      const msg = host.ui.t('error_settings_save_failed');
      setSaveError(msg);
      toast.failure(msg);
    } finally {
      setSaving(false);
    }
  }

  return { settings, saveError, saving, update, resetDefaults };
}

function StylingControls(props: {
  host: ComponentProps['host'];
  settings: () => ReturnType<typeof readChatStylingSettings>;
  saving: () => boolean;
  onUpdate: (key: string, value: SettingValue) => Promise<void>;
}) {
  return (
    <div class="flex flex-col gap-3">
      <div class="flex flex-col gap-2">
        <ToggleSwitch
          size="md"
          checked={props.settings().userBubbles}
          disabled={props.saving()}
          label={props.host.ui.t('setting_user-bubbles_label')}
          onChange={(checked: boolean) => {
            void props.onUpdate('user-bubbles', checked);
          }}
        />
        <ToggleSwitch
          size="md"
          checked={props.settings().compactWorkRows}
          disabled={props.saving()}
          label={props.host.ui.t('setting_compact-work-rows_label')}
          onChange={(checked: boolean) => {
            void props.onUpdate('compact-work-rows', checked);
          }}
        />
        <ToggleSwitch
          size="md"
          checked={props.settings().labelShimmer}
          disabled={props.saving()}
          label={props.host.ui.t('setting_label-shimmer_label')}
          onChange={(checked: boolean) => {
            void props.onUpdate('label-shimmer', checked);
          }}
        />
        <ToggleSwitch
          size="md"
          checked={props.settings().codeChips}
          disabled={props.saving()}
          label={props.host.ui.t('setting_code-chips_label')}
          onChange={(checked: boolean) => {
            void props.onUpdate('code-chips', checked);
          }}
        />
      </div>

      <div class="flex flex-col gap-1">
        <span class="text-xs font-medium text-ink-muted">
          {props.host.ui.t('setting_composer_label')}
        </span>
        <Tabs
          aria-label={props.host.ui.t('setting_composer_label')}
          size="sm"
          value={props.settings().composer}
          disabled={props.saving()}
          options={[
            {
              value: 'default',
              label: props.host.ui.t('setting_composer_default'),
            },
            {
              value: 'raised',
              label: props.host.ui.t('setting_composer_raised'),
            },
          ]}
          onChange={(value: ComposerStyle) => {
            void props.onUpdate('composer', value);
          }}
        />
      </div>

      <div class="flex flex-col gap-1">
        <span class="text-xs font-medium text-ink-muted">
          {props.host.ui.t('setting_tool-rows_label')}
        </span>
        <Tabs
          aria-label={props.host.ui.t('setting_tool-rows_label')}
          size="sm"
          value={props.settings().toolRows}
          disabled={props.saving()}
          options={[
            {
              value: 'surface',
              label: props.host.ui.t('setting_tool-rows_surface'),
            },
            {
              value: 'outline',
              label: props.host.ui.t('setting_tool-rows_outline'),
            },
            {
              value: 'plain',
              label: props.host.ui.t('setting_tool-rows_plain'),
            },
          ]}
          onChange={(value: ToolRowStyle) => {
            void props.onUpdate('tool-rows', value);
          }}
        />
      </div>

      <div class="flex flex-col gap-1">
        <span class="text-xs font-medium text-ink-muted">
          {props.host.ui.t('setting_work-indicator_label')}
        </span>
        <Tabs
          aria-label={props.host.ui.t('setting_work-indicator_label')}
          size="sm"
          value={props.settings().workIndicator}
          disabled={props.saving()}
          options={[
            {
              value: 'rox',
              label: props.host.ui.t('setting_work-indicator_rox'),
            },
            {
              value: 'grid',
              label: props.host.ui.t('setting_work-indicator_grid'),
            },
            {
              value: 'dots',
              label: props.host.ui.t('setting_work-indicator_dots'),
            },
          ]}
          onChange={(value: WorkIndicatorStyle) => {
            void props.onUpdate('work-indicator', value);
          }}
        />
      </div>
    </div>
  );
}

export function StylePreviewPanel(props: ComponentProps) {
  const { settings, saveError, saving, update, resetDefaults } =
    useReactiveSettings(props.host);
  const slots = () => buildSlotMap(settings());
  const cssTokens = () => buildStyleSlotTokens(settings());
  const tokenEntries = () =>
    Object.entries(cssTokens()).filter(
      (entry): entry is [string, string] => typeof entry[1] === 'string'
    );

  return (
    <section
      class="flex flex-col gap-3 p-3 text-sm text-ink"
      data-ext-panel="rox.chat-styling/style-preview"
      data-rox-composer={settings().composer}
      data-rox-work-indicator={settings().workIndicator}
    >
      <Card variant={settings().composer === 'raised' ? 'raised' : 'outlined'}>
        <Card.Header>
          <div class="flex items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('panel_style_preview')}</Card.Title>
            <Badge variant="accent" size="xs">
              {props.host.ui.t('ui_preview_active_badge')}
            </Badge>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>

        <Card.Body class="flex flex-col gap-3">
          <div
            data-sample="user-message"
            class="rounded-xl border px-3 py-2 text-sm"
            style={{
              background: slots()['message-bg'],
              color: slots()['message-fg'],
              'border-color': slots()['message-border'],
            }}
          >
            <span>{props.host.ui.t('ui_preview_user_msg')} </span>
            <code
              data-sample="code-chip"
              class="rounded border px-1.5 py-0.5 text-xs"
              style={{
                background: slots()['inline-code-bg'],
                'border-color': slots()['inline-code-border'],
              }}
            >
              {props.host.ui.t('ui_preview_code_chip')}
            </code>
          </div>

          <div
            data-sample="tool-row"
            class="flex items-center justify-between rounded-lg border text-xs text-ink-muted"
            style={{
              background: slots()['tool-row-bg'],
              'border-color': slots()['tool-row-border'],
              padding: cssTokens()['--rox-chat-tool-row-padding'],
              gap: cssTokens()['--rox-chat-tool-row-gap'],
            }}
          >
            <span>{props.host.ui.t('ui_preview_tool_row')}</span>
            <div class="flex items-center gap-1.5">
              <Badge variant="outline" size="xs">
                {settings().workIndicator}
              </Badge>
              <Badge variant="secondary" size="xs">
                {settings().labelShimmer
                  ? props.host.ui.t('ui_preview_shimmer_on')
                  : props.host.ui.t('ui_preview_shimmer_off')}
              </Badge>
            </div>
          </div>

          <Surface
            data-sample="composer"
            class="rounded-xl px-3 py-2 text-xs text-ink-muted"
            style={{
              background: slots()['composer-bg'],
              'outline-color': slots()['composer-focus-ring'],
            }}
          >
            {props.host.ui.t('ui_preview_composer')}
          </Surface>
        </Card.Body>

        <Card.Footer>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={saving()}
            onClick={() => {
              void resetDefaults();
            }}
          >
            {props.host.ui.t('ui_reset_defaults')}
          </Button>
        </Card.Footer>
      </Card>

      <Card variant="outlined">
        <Card.Body>
          <StylingControls
            host={props.host}
            settings={settings}
            saving={saving}
            onUpdate={update}
          />
          <Show when={saveError()}>
            {(err) => (
              <p role="alert" class="mt-2 text-xs text-failure">
                {err()}
              </p>
            )}
          </Show>
        </Card.Body>
      </Card>

      <Card variant="ghost">
        <Card.Header>
          <Card.Title>
            {props.host.ui.t('ui_preview_tokens_heading')}
          </Card.Title>
        </Card.Header>
        <Card.Body class="flex flex-col gap-1">
          <For each={tokenEntries()}>
            {([name, value]) => (
              <div class="flex items-center justify-between gap-2 border-b border-edge-muted py-1 text-xs">
                <code class="text-ink">{name}</code>
                <code class="text-ink-muted">{value}</code>
              </div>
            )}
          </For>
        </Card.Body>
      </Card>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const { settings, saveError, saving, update, resetDefaults } =
    useReactiveSettings(props.host);

  return (
    <section
      class="flex flex-col gap-3 text-sm text-ink"
      data-ext-settings="rox.chat-styling"
    >
      <Card variant="outlined">
        <Card.Header>
          <div class="flex items-center justify-between gap-2">
            <Card.Title>{props.host.ui.t('panel_settings')}</Card.Title>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              onClick={() => {
                void props.host.ui.open('style-preview');
              }}
            >
              {props.host.ui.t('ui_open_preview')}
            </Button>
          </div>
          <Card.Description>
            {props.host.ui.t('help_overview')}
          </Card.Description>
        </Card.Header>

        <Card.Body>
          <StylingControls
            host={props.host}
            settings={settings}
            saving={saving}
            onUpdate={update}
          />
          <Show when={saveError()}>
            {(err) => (
              <p role="alert" class="mt-2 text-xs text-failure">
                {err()}
              </p>
            )}
          </Show>
        </Card.Body>

        <Card.Footer>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={saving()}
            onClick={() => {
              void resetDefaults();
            }}
          >
            {props.host.ui.t('ui_reset_defaults')}
          </Button>
        </Card.Footer>
      </Card>
    </section>
  );
}
