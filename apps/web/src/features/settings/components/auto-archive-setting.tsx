import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  useAutoArchivePreferencesQuery,
  useSetAutoArchivePreferencesMutation,
} from '@queries/agents/auto-archive-preferences';
import type { AutoArchivePreferencesBody } from '@service-agent-harness/client';
import { SettingsCard, SettingsSection } from '../primitives';
import { PreferenceSwitchRow } from './preference-switch-row';

/** When the user's agent sessions archive themselves; each session can override. */
export function AutoArchiveSetting() {
  const preferences = useAutoArchivePreferencesQuery();
  const setPreferences = useSetAutoArchivePreferencesMutation();

  const saved = (preference: keyof AutoArchivePreferencesBody) =>
    preferences.isPending ? undefined : preferences.data?.[preference];

  const save = async (
    preference: keyof AutoArchivePreferencesBody,
    enabled: boolean
  ) => {
    if (preferences.isPending || !preferences.data) return;
    try {
      await setPreferences.mutateAsync({
        ...preferences.data,
        [preference]: enabled,
      });
    } catch {
      toast.failure(t('entityActions.toastAutoArchiveFailed'));
    }
  };

  const PreferenceRow = (props: {
    preference: keyof AutoArchivePreferencesBody;
    label: string;
    description: string;
  }) => (
    <PreferenceSwitchRow
      label={props.label}
      description={props.description}
      value={saved(props.preference)}
      loading={preferences.isPending}
      onRetry={() =>
        fireAndForget(preferences.refetch(), 'auto-archive-preferences')
      }
      onChange={(enabled) =>
        fireAndForget(
          save(props.preference, enabled),
          'auto-archive-preferences'
        )
      }
    />
  );

  return (
    <SettingsSection
      title={t('agentAutoArchive.title')}
      description={t('agentAutoArchive.description')}
    >
      <SettingsCard class="@container">
        <PreferenceRow
          preference="onPullRequestMerged"
          label={t('agentAutoArchive.pullRequestsMerge')}
          description={t('agentAutoArchive.pullRequestsMergeDescription')}
        />
        <PreferenceRow
          preference="onRuntimeClosed"
          label={t('agentAutoArchive.sessionCloses')}
          description={t('agentAutoArchive.sessionClosesDescription')}
        />
      </SettingsCard>
    </SettingsSection>
  );
}
