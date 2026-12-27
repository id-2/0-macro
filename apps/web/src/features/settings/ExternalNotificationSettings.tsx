import { t } from '@app/lib/i18n';
import { ToggleSwitch } from '@ui';
import { Show } from 'solid-js';
import { ToggleSkeleton } from './components/settings-skeletons';
import { SettingsCard, SettingsRow, SettingsSection } from './primitives';

/** Delivery of messages from chats in other apps, such as linked WhatsApp. */
export function ExternalNotificationSettings(props: {
  whatsappOnMobile: boolean;
  /** The saved value is not known yet, so no switch shows. */
  loading: boolean;
  onWhatsappOnMobileChange: (enabled: boolean) => void;
}) {
  return (
    <SettingsSection title={t('settingsNotifications.external')}>
      <SettingsCard>
        <SettingsRow
          label={t('settingsNotifications.whatsappMobile')}
          target="WhatsApp on mobile"
          description={t('settingsNotifications.whatsappMobileDescription')}
        >
          <Show when={!props.loading} fallback={<ToggleSkeleton />}>
            <ToggleSwitch
              size="md"
              label={t('settingsNotifications.whatsappMobile')}
              labelClass="sr-only"
              checked={props.whatsappOnMobile}
              onChange={props.onWhatsappOnMobileChange}
            />
          </Show>
        </SettingsRow>
      </SettingsCard>
    </SettingsSection>
  );
}
