import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { LoadFailed } from '../components/loaded';
import { useBotProfile } from '../context/bot-profile-context';
import { createChange } from '../primitives/lifecycle';
import type { ProfileTabProps } from '../views/shared/tabs';

/** An API key left from before Rox chose the bot's model, for its owner to
 *  remove. Nothing for a bot without one. */
export function ApiKeySection(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const source = capabilities.apiKey(() => props.bot.id);
  const change = createChange();
  const remove = async () => {
    const outcome = await change.run(() => source.remove());
    if (outcome && !outcome.ok)
      toast.failure(t('botProfile.apiKeyRemoveFailed'));
  };

  return (
    <>
      <Show when={source.key.status() === 'failed'}>
        <LoadFailed
          message={t('botProfile.apiKeyUnknown')}
          onRetry={() => source.key.retry()}
        />
      </Show>
      <Show when={source.key.data()?.provider}>
        {(provider) => (
          <SettingsSection title={t('botProfile.apiKey')}>
            <SettingsCard>
              <SettingsRow
                stackOnNarrow
                label={t('botProfile.apiKeyFor', { provider: provider() })}
                description={t('botProfile.apiKeyUnused', {
                  provider: provider(),
                })}
              >
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={change.pending()}
                  onClick={() => fireAndForget(remove(), 'bot-profile')}
                >
                  {t('botProfile.apiKeyRemove')}
                </Button>
              </SettingsRow>
            </SettingsCard>
          </SettingsSection>
        )}
      </Show>
    </>
  );
}
