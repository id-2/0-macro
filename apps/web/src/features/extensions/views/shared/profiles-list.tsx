import { t } from '@app/lib/i18n';
import { Badge, Button } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import type { ExtensionPack, ExtensionProfile } from '../../core/types';

/** The Profiles tab: each profile, its kind, how many extensions are on, plus packs (U19) and optional theme selector (U20). */
export function ProfilesList(props: {
  profiles: ExtensionProfile[];
  selectedId: string | undefined;
  inUseId: string | undefined;
  packs?: ExtensionPack[];
  busyPackId?: string;
  onManage: (profileId: string) => void;
  onInstallPack?: (packId: string) => void;
  themeSlot?: JSX.Element;
}) {
  return (
    <div class="flex flex-col gap-6">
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
      <Show when={props.themeSlot}>{props.themeSlot}</Show>
      <Show when={(props.packs ?? []).length > 0}>
        <section
          aria-labelledby="extension-packs-title"
          class="flex flex-col gap-3 rounded-lg border border-edge-muted bg-surface p-3"
          data-section="packs"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h2
              id="extension-packs-title"
              class="text-sm font-semibold text-ink"
            >
              {t('extensions.packsTitle')}
            </h2>
            <Badge size="xs" variant="secondary">
              {String((props.packs ?? []).length)}
            </Badge>
          </div>
          <p class="text-xs text-ink-muted">{t('extensions.packsSubtitle')}</p>
          <ul class="flex flex-col divide-y divide-edge-muted">
            <For each={props.packs ?? []}>
              {(pack) => (
                <li
                  class="flex flex-wrap items-center gap-3 py-2"
                  data-pack={pack.id}
                >
                  <div class="min-w-0 flex-1">
                    <p class="truncate text-sm font-medium text-ink">
                      {pack.name}
                    </p>
                    <p class="text-xs text-ink-muted">{pack.description}</p>
                    <p class="mt-1 font-mono text-xs text-ink-muted">
                      {pack.packages.join(', ')}
                    </p>
                  </div>
                  <Show when={props.onInstallPack}>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      disabled={props.busyPackId === pack.id}
                      onClick={() => props.onInstallPack?.(pack.id)}
                    >
                      {t('extensions.packsInstall')}
                    </Button>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>
    </div>
  );
}
