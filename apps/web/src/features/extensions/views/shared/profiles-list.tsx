import { t } from '@app/lib/i18n';
import { Badge, Button } from '@ui';
import { For, Show } from 'solid-js';
import type { ExtensionProfile } from '../../core/types';

/** The Profiles tab: each profile, its kind, how many extensions are on. */
export function ProfilesList(props: {
  profiles: ExtensionProfile[];
  selectedId: string | undefined;
  inUseId: string | undefined;
  onManage: (profileId: string) => void;
}) {
  return (
    <Show
      when={props.profiles.length > 0}
      fallback={
        <p class="p-4 text-sm text-ink-muted">
          {t('extensions.profilesEmpty')}
        </p>
      }
    >
      <ul class="flex flex-col divide-y divide-edge-muted">
        <For each={props.profiles}>
          {(profile) => (
            <li
              class="flex items-center gap-3 py-2 touch:min-h-[44px]"
              data-profile={profile.id}
            >
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium text-ink">
                  {profile.name}
                </p>
                <p class="flex gap-2 text-xs text-ink-muted">
                  <span>
                    {profile.kind === 'team'
                      ? t('extensions.profileTeam')
                      : t('extensions.profilePersonal')}
                  </span>
                  <span>
                    {t('extensions.profileExtensionsCount', {
                      count: profile.enabledCount,
                    })}
                  </span>
                </p>
              </div>
              <Show when={profile.id === props.inUseId}>
                <Badge size="xs" variant="success">
                  {t('extensions.profileInUse')}
                </Badge>
              </Show>
              <Button
                type="button"
                size="sm"
                variant={
                  profile.id === props.selectedId ? 'primary' : 'secondary'
                }
                aria-pressed={profile.id === props.selectedId}
                onClick={() => props.onManage(profile.id)}
              >
                {t('extensions.profileManage')}
              </Button>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}
