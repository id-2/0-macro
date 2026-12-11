// SolidJS views for `rox.chat-styling` (B20).
import type { ComponentProps } from '@macro-inc/extension-sdk';
import { buildSlotMap, normalizeChatStylingSettings } from './styling';

function readSettingsRecord(props: ComponentProps): Record<string, unknown> {
  return {
    'user-bubbles': props.host.settings.get('user-bubbles'),
    composer: props.host.settings.get('composer'),
    'tool-rows': props.host.settings.get('tool-rows'),
    'compact-work-rows': props.host.settings.get('compact-work-rows'),
    'work-indicator': props.host.settings.get('work-indicator'),
    'label-shimmer': props.host.settings.get('label-shimmer'),
    'code-chips': props.host.settings.get('code-chips'),
  };
}

export function StylePreviewPanel(props: ComponentProps) {
  const settings = () =>
    normalizeChatStylingSettings(readSettingsRecord(props));
  const slots = () => buildSlotMap(settings());

  return (
    <section
      data-ext-panel="rox.chat-styling/style-preview"
      data-rox-composer={settings().composer}
      data-rox-work-indicator={settings().workIndicator}
    >
      <h3>{props.host.ui.t('panel_style_preview')}</h3>
      <div
        data-sample="user-message"
        style={{
          background: slots()['message-bg'],
          color: slots()['message-fg'],
        }}
      >
        {props.host.ui.t('ui_preview_user_msg')}
      </div>
      <div
        data-sample="tool-row"
        style={{ background: slots()['tool-row-bg'] }}
      >
        {props.host.ui.t('ui_preview_tool_row')}
      </div>
    </section>
  );
}

export function SettingsPage(props: ComponentProps) {
  const settings = () =>
    normalizeChatStylingSettings(readSettingsRecord(props));
  return (
    <section data-ext-settings="rox.chat-styling">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>
        {props.host.ui.t('setting_user-bubbles_label')}:{' '}
        {String(settings().userBubbles)}
      </p>
      <p>
        {props.host.ui.t('setting_composer_label')}: {settings().composer}
      </p>
      <p>
        {props.host.ui.t('setting_tool-rows_label')}: {settings().toolRows}
      </p>
      <p>
        {props.host.ui.t('setting_work-indicator_label')}:{' '}
        {settings().workIndicator}
      </p>
      <p>
        {props.host.ui.t('setting_code-chips_label')}:{' '}
        {String(settings().codeChips)}
      </p>
    </section>
  );
}
