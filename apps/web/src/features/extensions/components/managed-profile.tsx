import { t } from '@app/lib/i18n';
import { Badge, Button } from '@ui';
import { For, Show } from 'solid-js';
import type { ProfileComposition } from '../core/card-model';
import type { ExtensionProfile } from '../core/types';

/**
 * Names the profile the Installed tab manages, says whether the person's
 * sessions use it, and what state its extensions are in.
 */
export function ManagedProfile(props: {
  profile: ExtensionProfile;
  /** The profile the person's sessions use now. */
  inUse: ExtensionProfile | undefined;
  /** Undefined until the list is loaded, or while a search narrows it. */
  composition: ProfileComposition | undefined;
  onShowAll: () => void;
}) {
  const counts = () => {
    const composition = props.composition;
    if (!composition) return [];
    return [
      composition.active > 0 &&
        t('extensions.profileCountActive', { count: composition.active }),
      composition.off > 0 &&
        t('extensions.profileCountOff', { count: composition.off }),
      composition.updates > 0 &&
        t('extensions.profileCountUpdates', { count: composition.updates }),
      composition.attention > 0 &&
        t('extensions.profileCountAttention', { count: composition.attention }),
    ].filter((text) => text !== false);
  };
  return (
    <section
      aria-labelledby="managed-profile-title"
      class="mb-4 flex flex-wrap items-start gap-x-4 gap-y-3 rounded-2xl bg-accent-bg p-4"
      data-section="managed-profile"
    >
      <div class="min-w-0 flex-1 basis-72">
        <p class="text-xs text-ink-muted">{t('extensions.profileManaging')}</p>
        <div class="flex flex-wrap items-center gap-2">
          <h2
            id="managed-profile-title"
            class="text-base font-semibold text-ink wrap-anywhere"
          >
            {props.profile.name}
          </h2>
          <Badge size="xs" variant="secondary">
            {props.profile.kind === 'team'
              ? t('extensions.profileTeam')
              : t('extensions.profilePersonal')}
          </Badge>
        </div>
        <p class="mt-1 text-xs text-ink-muted">
          <Show
            when={props.inUse && props.inUse.id !== props.profile.id}
            fallback={t('extensions.profileSame')}
          >
            {t('extensions.profileOther', { name: props.inUse?.name ?? '' })}
          </Show>
        </p>
        <Show when={counts().length > 0}>
          <ul class="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-xs text-ink">
            <For each={counts()}>{(text) => <li>{text}</li>}</For>
          </ul>
        </Show>
      </div>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        class="touch:h-11"
        onClick={() => props.onShowAll()}
      >
        {t('extensions.profileAll')}
      </Button>
    </section>
  );
}
