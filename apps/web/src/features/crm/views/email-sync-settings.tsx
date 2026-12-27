import { t } from '@app/lib/i18n';
import { ToggleSwitch } from '@ui';
import { Spinner } from '@ui/components/Spinner';
import { Show } from 'solid-js';
import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '../../settings/primitives';
import { useIsTeamAdmin, useTeamCrmConfig } from './use-crm';

function PersonalEmailsRow() {
  const isTeamAdmin = useIsTeamAdmin();
  const settings = useTeamCrmConfig();
  const excluded = () => settings.config().excludePersonalEmails ?? true;
  return (
    <SettingsRow
      label={t('crmExtra.keepPersonalOut')}
      description={
        isTeamAdmin()
          ? t('crmExtra.keepPersonalOutAdmin')
          : t('crmExtra.keepPersonalOutMember')
      }
    >
      <Show when={settings.update.isPending}>
        <Spinner
          size="sm"
          label={t('crmExtra.savingShort')}
          class="text-ink-muted"
        />
      </Show>
      <ToggleSwitch
        size="md"
        label={t('crmExtra.keepPersonalOut')}
        labelClass="sr-only"
        checked={excluded()}
        disabled={
          !isTeamAdmin() || settings.isLoading() || settings.update.isPending
        }
        onChange={(next) =>
          settings.update.mutate({ excludePersonalEmails: next })
        }
      />
    </SettingsRow>
  );
}

/** Team controls over what email sync brings into the CRM. */
export function EmailSyncSection(props: { hideBlockedDomains?: boolean } = {}) {
  return (
    <SettingsSection title={t('crmExtra.emailSync')}>
      <SettingsCard>
        <PersonalEmailsRow />
      </SettingsCard>
    </SettingsSection>
  );
}
