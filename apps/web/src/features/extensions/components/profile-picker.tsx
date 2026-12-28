import { t } from '@app/lib/i18n';
import { Tabs } from '@ui';
import { Show } from 'solid-js';
import type { ExtensionProfile } from '../core/types';

/**
 * Chooses the profile this surface manages. The choice is written to the URL
 * by the host; this control only reports it.
 */
export function ProfilePicker(props: {
  profiles: ExtensionProfile[];
  selectedId: string | undefined;
  onSelect: (profileId: string) => void;
}) {
  return (
    <Show when={props.profiles.length > 1}>
      <Tabs
        aria-label={t('extensions.profileLabel')}
        size="sm"
        wrap
        options={props.profiles.map((profile) => ({
          value: profile.id,
          label: profile.name,
          count: profile.installedCount,
        }))}
        value={props.selectedId}
        onChange={props.onSelect}
      />
    </Show>
  );
}
