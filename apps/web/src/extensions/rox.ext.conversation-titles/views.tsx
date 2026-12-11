// SolidJS settings view for `rox.ext.conversation-titles` (D20).

import type { ComponentProps } from '@macro-inc/extension-sdk';
import { type JSX, Show } from 'solid-js';

export function SettingsPage(props: ComponentProps): JSX.Element {
  const targetWords = () =>
    props.host.settings.get<number>('target-words') ?? 5;
  const targetCjk = () =>
    props.host.settings.get<number>('target-cjk-characters') ?? 10;
  const maxBytes = () =>
    props.host.settings.get<number>('max-input-bytes') ?? 4096;
  const scope = () =>
    props.host.settings.get<string>('scope') ?? 'classic-chats';
  const hasPerms = () =>
    props.host.permissions.has('sessions.read') &&
    props.host.permissions.has('sessions.write') &&
    props.host.permissions.has('model.call');

  return (
    <div
      class="flex flex-col gap-2 text-sm"
      data-testid="conversation-titles-settings"
    >
      <span>
        {props.host.ui.t('setting_target-words_label')}: {targetWords()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_target-cjk-characters_label')}: {targetCjk()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_max-input-bytes_label')}: {maxBytes()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_scope_label')}: {scope()}
      </span>
      <Show
        when={hasPerms()}
        fallback={
          <span role="alert" class="text-xs">
            {props.host.ui.t('error_permission_denied')}
          </span>
        }
      >
        <span class="text-xs text-ink-muted">
          {props.host.ui.t('ui_diag_ok')}
        </span>
      </Show>
    </div>
  );
}
