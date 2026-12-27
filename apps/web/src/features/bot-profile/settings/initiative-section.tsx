import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { ToggleSwitch } from '@ui';
import { createSignal } from 'solid-js';
import { Loaded } from '../components/loaded';
import { useBotProfile } from '../context/bot-profile-context';
import type { ProfileTabProps } from '../views/shared/tabs';

/** Whether the bot looks around on its own and suggests work in its chat. */
export function InitiativeSection(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const source = capabilities.initiative(() => props.bot.id);
  // What was just chosen, until the server's answer is read.
  const [chosen, setChosen] = createSignal<boolean>();

  const change = async (enabled: boolean) => {
    setChosen(enabled);
    const outcome = await source.setEnabled(enabled);
    setChosen(undefined);
    if (!outcome.ok) toast.failure(t('botProfile.saveFailed'));
  };

  return (
    <SettingsSection
      title={t('botProfile.initiative')}
      description={t('botProfile.initiativeDescription')}
    >
      <Loaded
        read={source.initiative}
        label={t('botProfile.initiativeLoading')}
        rows={1}
        control="toggle"
      >
        {(initiative) => (
          <SettingsCard>
            <SettingsRow
              label={t('botProfile.initiativeLabel')}
              description={t('botProfile.initiativeCost')}
            >
              <ToggleSwitch
                size="md"
                label={t('botProfile.initiativeLabel')}
                labelClass="sr-only"
                checked={chosen() ?? initiative().enabled}
                disabled={chosen() !== undefined}
                onChange={(enabled) =>
                  fireAndForget(change(enabled), 'bot-profile')
                }
              />
            </SettingsRow>
          </SettingsCard>
        )}
      </Loaded>
    </SettingsSection>
  );
}
