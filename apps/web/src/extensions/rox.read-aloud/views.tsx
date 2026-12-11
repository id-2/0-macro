// SolidJS UI contributions for `rox.read-aloud` (D22).
import type { ComponentProps } from '@macro-inc/extension-sdk';
import type { JSX } from 'solid-js';

export function ReadAloudSettingsPage(props: ComponentProps): JSX.Element {
  const synth = () =>
    String(props.host.settings.get('synthesizer') ?? 'device');
  const voice = () => String(props.host.settings.get('voice') ?? 'default');
  return (
    <div class="flex flex-col gap-2 text-sm" data-testid="read-aloud-settings">
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <div class="text-xs" data-testid="read-aloud-synth">
        {props.host.ui.t('setting_synthesizer_label')}: {synth()}
      </div>
      <div class="text-xs text-ink-muted" data-testid="read-aloud-voice">
        {props.host.ui.t('setting_voice_label')}: {voice()}
      </div>
    </div>
  );
}
