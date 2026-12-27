import { t } from '@app/lib/i18n';
import { Badge, Button, cn } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import type { ExtensionProfile } from '../../core/types';
import type { PackView } from '../../primitives/screen';

/** The Profiles tab: each profile, its kind, how many extensions it has, plus packs (U19) and optional theme selector (U20). */
export function ProfilesList(props: {
  profiles: ExtensionProfile[];
  selectedId: string | undefined;
  inUseId: string | undefined;
  packs?: PackView[];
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
        <ul class="grid grid-cols-1 gap-3 @[680px]/extensions:grid-cols-2">
          <For each={props.profiles}>
            {(profile) => {
              const managed = () => profile.id === props.selectedId;
              return (
                <li
                  class={cn(
                    'flex flex-col gap-3 rounded-2xl border p-4',
                    managed()
                      ? 'border-accent bg-accent-bg'
                      : 'border-edge-muted bg-surface'
                  )}
                  data-profile={profile.id}
                >
                  <div class="min-w-0">
                    <p class="text-sm font-semibold text-ink wrap-anywhere">
                      {profile.name}
                    </p>
                    <p class="mt-0.5 flex flex-wrap gap-x-2 text-xs text-ink-muted">
                      <span>
                        {profile.kind === 'team'
                          ? t('extensions.profileTeam')
                          : t('extensions.profilePersonal')}
                      </span>
                      <span>
                        {t('extensions.profileExtensionsCount', {
                          count: profile.installedCount,
                        })}
                      </span>
                    </p>
                  </div>
                  <div class="flex flex-wrap items-center gap-2">
                    <Show when={managed()}>
                      <Badge size="xs" variant="accent">
                        {t('extensions.profileManaged')}
                      </Badge>
                    </Show>
                    <Show when={profile.id === props.inUseId}>
                      <Badge size="xs" variant="success">
                        {t('extensions.profileInUse')}
                      </Badge>
                    </Show>
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      class="ml-auto touch:h-11"
                      aria-pressed={managed()}
                      onClick={() => props.onManage(profile.id)}
                    >
                      {t('extensions.profileManage')}
                    </Button>
                  </div>
                </li>
              );
            }}
          </For>
        </ul>
      </Show>
      <Show when={props.themeSlot}>{props.themeSlot}</Show>
      <Show when={(props.packs ?? []).length > 0}>
        <section
          aria-labelledby="extension-packs-title"
          class="flex flex-col gap-3 rounded-2xl border border-edge-muted bg-surface p-4"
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
          <ul class="flex flex-col divide-y divide-divider">
            <For each={props.packs ?? []}>
              {(pack) => (
                <li
                  class="flex flex-wrap items-center gap-3 py-2"
                  data-pack={pack.id}
                >
                  <div class="min-w-0 flex-1 basis-72">
                    <p class="text-sm font-medium text-ink wrap-anywhere">
                      {pack.name}
                    </p>
                    <p class="text-xs text-ink-muted">{pack.description}</p>
                    <ul class="mt-1.5 flex flex-wrap gap-1.5">
                      <For each={pack.items}>
                        {(item) => (
                          <li>
                            <Badge
                              size="xs"
                              variant={item.installed ? 'success' : 'outline'}
                            >
                              {item.installed
                                ? t('extensions.packItemInstalled', {
                                    name: item.name,
                                  })
                                : item.name}
                            </Badge>
                          </li>
                        )}
                      </For>
                    </ul>
                  </div>
                  <Show
                    when={pack.next}
                    fallback={
                      <Show when={pack.known}>
                        <p class="text-xs text-ink-muted">
                          {t('extensions.packComplete')}
                        </p>
                      </Show>
                    }
                  >
                    {(next) => (
                      <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        class="touch:h-11"
                        disabled={props.busyPackId === pack.id}
                        onClick={() => props.onInstallPack?.(pack.id)}
                      >
                        {t('extensions.packInstallNext', { name: next().name })}
                      </Button>
                    )}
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
