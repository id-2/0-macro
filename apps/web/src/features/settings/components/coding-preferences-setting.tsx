import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  useCodingPreferencesQuery,
  useSetCodingPreferencesMutation,
} from '@queries/agents/coding-preferences';
import type { CodingPreferencesBody } from '@service-agent-harness/client';
import { match } from 'ts-pattern';
import { DefaultRepository } from '../DefaultRepository';
import { SettingsCard, SettingsSection } from '../primitives';
import { PreferenceSwitchRow } from './preference-switch-row';

/** Defaults for the user's new coding sessions: repository, tasks, and pull requests. */
export function CodingPreferencesSetting() {
  const preferences = useCodingPreferencesQuery();
  const setPreferences = useSetCodingPreferencesMutation();
  const saved = (preference: keyof CodingPreferencesBody) =>
    preferences.isPending ? undefined : preferences.data?.[preference];

  const save = async (
    preference: keyof CodingPreferencesBody,
    enabled: boolean
  ) => {
    if (preferences.isPending || !preferences.data) return;
    try {
      await setPreferences.mutateAsync({
        ...preferences.data,
        [preference]: enabled,
      });
    } catch {
      toast.failure(t('aiStudio.updateFailed'));
    }
  };

  const PreferenceRow = (props: {
    preference: keyof CodingPreferencesBody;
    label: string;
    on: string;
    off: string;
    /** What it decides, while whether it is on isn't known. */
    about: string;
  }) => (
    <PreferenceSwitchRow
      label={props.label}
      description={match(saved(props.preference))
        .with(true, () => props.on)
        .with(false, () => props.off)
        .with(undefined, () => props.about)
        .exhaustive()}
      value={saved(props.preference)}
      loading={preferences.isPending}
      onRetry={() => fireAndForget(preferences.refetch(), 'coding-preferences')}
      onChange={(enabled) =>
        fireAndForget(save(props.preference, enabled), 'coding-preferences')
      }
    />
  );

  return (
    <SettingsSection
      title={t('aiStudio.codingTitle')}
      description={t('aiStudio.codingDescription')}
    >
      <SettingsCard class="@container">
        <DefaultRepository />
        <PreferenceRow
          preference="createTasks"
          label={t('aiStudio.createTasks')}
          on={t('aiStudio.createTasksOn')}
          off={t('aiStudio.createTasksOff')}
          about={t('aiStudio.createTasksAbout')}
        />
        <PreferenceRow
          preference="openPullRequests"
          label={t('aiStudio.openPullRequests')}
          on={t('aiStudio.openPullRequestsOn')}
          off={t('aiStudio.openPullRequestsOff')}
          about={t('aiStudio.openPullRequestsAbout')}
        />
      </SettingsCard>
    </SettingsSection>
  );
}
