import { t } from '@app/lib/i18n';
import { useUserId } from '@core/context/user';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import { queryReadyGate } from '@queries/gate';
import { supportParticipantsQueryOptions } from '@queries/support/support';
import { useQuery } from '@tanstack/solid-query';
import { cn } from '@ui';
import { createMemo, createSignal, createUniqueId, For, Show } from 'solid-js';
import {
  PresenceAvatar,
  participantName,
  presenceLabel,
} from '../components/presence';
import { useSupportViewer } from '../primitives/support-access';

const SHOWN_AVATARS = 5;

/** Everyone in a support channel and whether they are connected. */
export function SupportPeople(props: { channelId: string; note?: string }) {
  const userId = useUserId();
  const listId = createUniqueId();
  const [open, setOpen] = createSignal(false);
  const query = useQuery(() =>
    supportParticipantsQueryOptions(userId(), props.channelId)
  );
  // Support first, then who is online, then by name.
  const people = createMemo(() =>
    [...(queryReadyGate(query) ? query.data : [])].sort(
      (a, b) =>
        Number(b.isSupport) - Number(a.isSupport) ||
        Number(b.online === true) - Number(a.online === true) ||
        participantName(a).localeCompare(participantName(b))
    )
  );
  const onlineCount = () => people().filter(({ online }) => online).length;
  const summary = () => {
    const count = t('supportDesk.people', { count: people().length });
    return people().some(({ online }) => online != null)
      ? `${count} · ${t('supportDesk.onlineCount', { count: onlineCount() })}`
      : count;
  };

  return (
    <Show when={people().length > 0}>
      <section
        aria-label={t('supportDesk.participants')}
        class="pointer-events-auto shrink-0 border-b border-edge-muted px-3 py-1.5 text-xs text-ink-muted"
      >
        <button
          type="button"
          aria-expanded={open()}
          aria-controls={listId}
          onClick={() => setOpen(!open())}
          class="flex min-h-8 w-full min-w-0 items-center gap-2 rounded-lg px-1 text-left outline-none focus-visible:outline-2 focus-visible:outline-accent not-touch:hover:bg-hover touch:min-h-11"
        >
          <span class="flex shrink-0 gap-1.5">
            <For each={people().slice(0, SHOWN_AVATARS)}>
              {(person) => <PresenceAvatar participant={person} />}
            </For>
          </span>
          <span class="min-w-0 flex-1 truncate">{summary()}</span>
          <CaretDownIcon
            class={cn('size-3 shrink-0', open() && 'rotate-180')}
            aria-hidden="true"
          />
        </button>
        <Show when={open()}>
          <ul id={listId} class="max-h-56 overflow-y-auto py-1">
            <For each={people()}>
              {(person) => (
                <li class="flex min-h-8 items-center gap-2 px-1">
                  <PresenceAvatar participant={person} />
                  <span class="ph-no-capture min-w-0 flex-1 truncate text-sm text-ink">
                    {participantName(person)}
                  </span>
                  <Show when={person.online != null}>
                    <span class="shrink-0">
                      {presenceLabel(person.online === true)}
                    </span>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
        <Show when={props.note}>
          <p class="px-1 pb-1 leading-5">{props.note}</p>
        </Show>
      </section>
    </Show>
  );
}

/** The same people for a workspace's own members, above their channel. */
export function MemberSupportPeople(props: { channelId: string }) {
  const viewer = useSupportViewer();
  return (
    <Show when={viewer()?.channelId === props.channelId}>
      <SupportPeople
        channelId={props.channelId}
        note={t('supportDesk.memberNote')}
      />
    </Show>
  );
}
