import { SettingsSection } from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { createSignal } from 'solid-js';
import { SaveForm } from '../components/save-form';
import { useBotProfile } from '../context/bot-profile-context';
import type { ProfileTabProps } from '../views/shared/tabs';

/** What the bot is told to do, always in view and editable by its owner. */
export function InstructionsForm(props: ProfileTabProps) {
  const { slots } = useBotProfile();
  const [draft, setDraft] = createSignal<string>();
  const text = () => draft() ?? props.bot.instructions;

  return (
    <SettingsSection
      title={t('botProfile.instructions')}
      description={t('botProfile.instructionsDescription')}
    >
      <SaveForm
        label={t('botProfile.instructions')}
        dirty={text() !== props.bot.instructions}
        save={() => props.source.saveInstructions(text().trim())}
        onSaved={() => setDraft(undefined)}
      >
        {(saving) => (
          <slots.InstructionsEditor
            markdown={text()}
            onChange={setDraft}
            disabled={saving()}
            placeholder={t('botProfile.instructionsPlaceholder')}
          />
        )}
      </SaveForm>
    </SettingsSection>
  );
}
