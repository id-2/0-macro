// SolidJS UI contributions for `rox.voice-input` (D21).
import type { ComponentProps } from '@macro-inc/extension-sdk';
import type { JSX } from 'solid-js';

export function VoiceSettingsPage(props: ComponentProps): JSX.Element {
  const provider = () => String(props.host.settings.get('provider') ?? 'auto');
  const cloudConsent = () =>
    props.host.settings.get<boolean>('cloud-upload-consent') === true;

  return (
    <div class="flex flex-col gap-2 text-sm" data-testid="voice-input-settings">
      <h3 class="font-medium">{props.host.ui.t('panel_settings')}</h3>
      <div class="text-xs" data-testid="voice-provider-value">
        {props.host.ui.t('setting_provider_label')}: {provider()}
      </div>
      <div class="text-xs text-ink-muted" data-testid="voice-consent-value">
        {props.host.ui.t('setting_cloud_consent_label')}:{' '}
        {cloudConsent() ? 'on' : 'off'}
      </div>
    </div>
  );
}
