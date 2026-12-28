import { t } from '@app/lib/i18n';
import { UserIcon } from '@core/component/UserIcon';
import { getDisplayName, tryRoxId } from '@core/user';
import type { SupportParticipant } from '@service-storage/support';
import { cn } from '@ui';
import { Show } from 'solid-js';

export function participantName(participant: SupportParticipant): string {
  return participant.isSupport
    ? t('supportDesk.supportName')
    : getDisplayName(tryRoxId(participant.userId)) || participant.userId;
}

export function presenceLabel(online: boolean): string {
  return online ? t('supportDesk.online') : t('supportDesk.offline');
}

/** An avatar with its owner's connection state, when that is known. */
export function PresenceAvatar(props: {
  participant: SupportParticipant;
  size?: 'sm' | 'md';
}) {
  const name = () => participantName(props.participant);
  return (
    <span class="relative inline-flex shrink-0">
      <UserIcon
        id={props.participant.userId}
        name={name()}
        size={props.size ?? 'sm'}
        suppressClick
        showTooltip={false}
      />
      <Show when={props.participant.online != null}>
        <PresenceDot
          online={props.participant.online === true}
          class="absolute -right-0.5 -bottom-0.5"
        />
      </Show>
    </span>
  );
}

/** Filled while online, a ring while offline, so color isn't the only cue. */
export function PresenceDot(props: { online: boolean; class?: string }) {
  return (
    <span
      role="img"
      aria-label={presenceLabel(props.online)}
      data-online={props.online}
      class={cn(
        'size-2.5 rounded-full border-2 ring-1',
        props.online
          ? 'border-panel bg-success ring-panel'
          : 'border-ink-extra-muted bg-panel ring-panel',
        props.class
      )}
    />
  );
}
